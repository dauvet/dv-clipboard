#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <CoreGraphics/CoreGraphics.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <Vision/Vision.h>
#import <dispatch/dispatch.h>
#include <stdlib.h>
#include <string.h>

static char *dup_nsstring(NSString *str) {
    if (!str) return NULL;
    const char *utf8 = [str UTF8String];
    if (!utf8) return NULL;
    return strdup(utf8);
}

static NSString *trim_str(NSString *s) {
    if (!s) return nil;
    NSString *trimmed = [s stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
    return trimmed.length > 0 ? trimmed : nil;
}

static void enable_ax_for_pid(pid_t pid) {
    if (pid <= 0) return;
    AXUIElementRef app = AXUIElementCreateApplication(pid);
    if (!app) return;
    // Force Electron / Chromium / custom apps to expose full accessibility trees.
    AXUIElementSetAttributeValue(app, CFSTR("AXManualAccessibility"), kCFBooleanTrue);
    AXUIElementSetAttributeValue(app, CFSTR("AXEnhancedUserInterface"), kCFBooleanTrue);
    CFRelease(app);
}

static NSString *copy_string_attr(AXUIElementRef elem, CFStringRef attr) {
    CFTypeRef val = NULL;
    if (AXUIElementCopyAttributeValue(elem, attr, &val) != kAXErrorSuccess || !val) {
        return nil;
    }
    NSString *result = nil;
    if (CFGetTypeID(val) == CFStringGetTypeID()) {
        result = trim_str((__bridge NSString *)val);
    } else if ([(__bridge id)val isKindOfClass:[NSAttributedString class]]) {
        result = trim_str([(__bridge NSAttributedString *)val string]);
    }
    CFRelease(val);
    return result;
}

static BOOL is_secure_element(AXUIElementRef elem) {
    NSString *role = copy_string_attr(elem, kAXRoleAttribute);
    return [role isEqualToString:@"AXSecureTextField"];
}

static BOOL is_input_role(NSString *role) {
    if (!role) return NO;
    return [role isEqualToString:@"AXTextArea"]
        || [role isEqualToString:@"AXTextField"]
        || [role isEqualToString:@"AXComboBox"]
        || [role isEqualToString:@"AXSearchField"];
}

static NSString *copy_raw_string_attr(AXUIElementRef elem, CFStringRef attr) {
    CFTypeRef val = NULL;
    if (AXUIElementCopyAttributeValue(elem, attr, &val) != kAXErrorSuccess || !val) {
        return nil;
    }
    NSString *result = nil;
    if (CFGetTypeID(val) == CFStringGetTypeID()) {
        result = (__bridge NSString *)val;
    } else if ([(__bridge id)val isKindOfClass:[NSAttributedString class]]) {
        result = [(__bridge NSAttributedString *)val string];
    }
    NSString *copy = result ? [NSString stringWithString:result] : nil;
    CFRelease(val);
    return copy;
}

static void collect_children_text(AXUIElementRef elem, int depth, NSMutableArray<NSString *> *parts, NSUInteger *visited) {
    if (!elem || depth > 3 || *visited >= 250 || is_secure_element(elem)) return;
    (*visited)++;

    NSString *role = copy_string_attr(elem, kAXRoleAttribute);
    if ([role isEqualToString:@"AXScrollBar"] || [role isEqualToString:@"AXButton"]) {
        return;
    }

    CFTypeRef childrenRef = NULL;
    if (AXUIElementCopyAttributeValue(elem, kAXChildrenAttribute, &childrenRef) != kAXErrorSuccess || !childrenRef) {
        return;
    }
    if (CFGetTypeID(childrenRef) == CFArrayGetTypeID()) {
        NSArray *children = (__bridge NSArray *)childrenRef;
        for (id item in children) {
            if (*visited >= 250) break;
            AXUIElementRef child = (__bridge AXUIElementRef)item;
            if (is_secure_element(child)) continue;

            NSString *childRole = copy_string_attr(child, kAXRoleAttribute);
            if ([childRole isEqualToString:@"AXScrollBar"] || [childRole isEqualToString:@"AXButton"]) {
                continue;
            }

            NSString *val = trim_str(copy_raw_string_attr(child, kAXValueAttribute));
            if (val) {
                [parts addObject:val];
            } else {
                collect_children_text(child, depth + 1, parts, visited);
            }
        }
    }
    CFRelease(childrenRef);
}

static NSString *copy_range_text(AXUIElementRef elem, CFIndex loc, CFIndex len) {
    if (len <= 0) return nil;
    CFRange range = CFRangeMake(loc, len);
    AXValueRef rangeVal = AXValueCreate(kAXValueCFRangeType, &range);
    if (!rangeVal) return nil;

    CFTypeRef strRef = NULL;
    AXError err = AXUIElementCopyParameterizedAttributeValue(
        elem, kAXStringForRangeParameterizedAttribute, rangeVal, &strRef);
    CFRelease(rangeVal);
    if (err != kAXErrorSuccess || !strRef) return nil;

    NSString *res = nil;
    if (CFGetTypeID(strRef) == CFStringGetTypeID()) {
        res = [NSString stringWithString:(__bridge NSString *)strRef];
    } else if ([(__bridge id)strRef isKindOfClass:[NSAttributedString class]]) {
        res = [NSString stringWithString:[(__bridge NSAttributedString *)strRef string]];
    }
    CFRelease(strRef);
    return res;
}

static NSString *extract_full_input_text(AXUIElementRef elem) {
    if (!elem || is_secure_element(elem)) return nil;

    NSString *best = trim_str(copy_raw_string_attr(elem, kAXValueAttribute));

    CFTypeRef countRef = NULL;
    if (AXUIElementCopyAttributeValue(elem, kAXNumberOfCharactersAttribute, &countRef) == kAXErrorSuccess && countRef) {
        if (CFGetTypeID(countRef) == CFNumberGetTypeID()) {
            CFIndex totalChars = 0;
            CFNumberGetValue((CFNumberRef)countRef, kCFNumberCFIndexType, &totalChars);
            CFIndex targetChars = MIN(totalChars, (CFIndex)500000);

            if (targetChars > 0 && (!best || (CFIndex)best.length < targetChars)) {
                // First try reading the full range in one call (fastest when supported).
                NSString *single = copy_range_text(elem, 0, targetChars);
                if (single && single.length > 0) {
                    if ((CFIndex)single.length >= targetChars) {
                        NSString *trimmed = trim_str(single);
                        if (trimmed && (!best || trimmed.length >= best.length)) {
                            best = trimmed;
                        }
                    } else {
                        // App capped a single AXStringForRange response; continue chunk-by-chunk.
                        NSMutableString *accum = [NSMutableString stringWithString:single];
                        CFIndex offset = (CFIndex)single.length;
                        while (offset < targetChars) {
                            CFIndex step = MIN((CFIndex)2048, targetChars - offset);
                            NSString *chunk = copy_range_text(elem, offset, step);
                            if (!chunk || chunk.length == 0) break;
                            [accum appendString:chunk];
                            offset += (CFIndex)chunk.length;
                        }
                        NSString *trimmed = trim_str(accum);
                        if (trimmed && (!best || trimmed.length > best.length)) {
                            best = trimmed;
                        }
                    }
                }
            }
        }
        CFRelease(countRef);
    }

    // Only fall back to children if AXValue and AXStringForRange produced nothing.
    if (!best) {
        NSMutableArray<NSString *> *childParts = [NSMutableArray array];
        NSUInteger visited = 0;
        collect_children_text(elem, 0, childParts, &visited);
        if (childParts.count > 0) {
            best = trim_str([childParts componentsJoinedByString:@"\n"]);
        }
    }

    return best;
}

static BOOL element_contains_point(AXUIElementRef elem, CGPoint pt) {
    CFTypeRef posRef = NULL;
    CFTypeRef sizeRef = NULL;
    if (AXUIElementCopyAttributeValue(elem, kAXPositionAttribute, &posRef) != kAXErrorSuccess || !posRef) {
        return NO;
    }
    if (AXUIElementCopyAttributeValue(elem, kAXSizeAttribute, &sizeRef) != kAXErrorSuccess || !sizeRef) {
        CFRelease(posRef);
        return NO;
    }
    CGPoint origin = CGPointZero;
    CGSize size = CGSizeZero;
    BOOL ok = AXValueGetValue((AXValueRef)posRef, kAXValueCGPointType, &origin)
           && AXValueGetValue((AXValueRef)sizeRef, kAXValueCGSizeType, &size);
    CFRelease(posRef);
    CFRelease(sizeRef);
    if (!ok || size.width <= 0 || size.height <= 0) return NO;
    return CGRectContainsPoint(CGRectMake(origin.x, origin.y, size.width, size.height), pt);
}

static NSString *extract_direct_text(AXUIElementRef elem) {
    if (!elem || is_secure_element(elem)) return nil;

    NSString *selected = copy_string_attr(elem, kAXSelectedTextAttribute);
    if (selected) return selected;

    NSString *role = copy_string_attr(elem, kAXRoleAttribute);
    if (is_input_role(role)) {
        NSString *fullInput = extract_full_input_text(elem);
        if (fullInput) return fullInput;
    }

    NSString *value = copy_string_attr(elem, kAXValueAttribute);
    if (value) return value;

    NSString *title = copy_string_attr(elem, kAXTitleAttribute);
    if (title) return title;

    NSString *desc = copy_string_attr(elem, kAXDescriptionAttribute);
    if (desc) return desc;

    NSString *help = copy_string_attr(elem, kAXHelpAttribute);
    if (help) return help;

    return nil;
}

static NSString *find_input_component_text(AXUIElementRef elem, pid_t appPid, CGPoint pt) {
    if (!elem) return nil;

    // 1. Walk up to 4 ancestors to prioritize the enclosing input component (e.g. AXTextArea)
    //    over a small inner AXStaticText / line child node.
    AXUIElementRef current = elem;
    CFRetain(current);
    for (int depth = 0; depth < 5; depth++) {
        if (is_secure_element(current)) {
            CFRelease(current);
            return nil;
        }
        NSString *role = copy_string_attr(current, kAXRoleAttribute);
        if (is_input_role(role)) {
            NSString *full = extract_full_input_text(current);
            CFRelease(current);
            if (full) return full;
            break;
        }
        CFTypeRef parentRef = NULL;
        if (AXUIElementCopyAttributeValue(current, kAXParentAttribute, &parentRef) != kAXErrorSuccess || !parentRef) {
            break;
        }
        CFRelease(current);
        current = (AXUIElementRef)parentRef;
    }
    CFRelease(current);

    // 2. If pointer is inside the app's focused input element, read that input's full text.
    if (appPid > 0) {
        AXUIElementRef appElem = AXUIElementCreateApplication(appPid);
        if (appElem) {
            CFTypeRef focusedRef = NULL;
            if (AXUIElementCopyAttributeValue(appElem, kAXFocusedUIElementAttribute, &focusedRef) == kAXErrorSuccess && focusedRef) {
                AXUIElementRef focused = (AXUIElementRef)focusedRef;
                if (!is_secure_element(focused)) {
                    NSString *role = copy_string_attr(focused, kAXRoleAttribute);
                    if (is_input_role(role) && element_contains_point(focused, pt)) {
                        NSString *full = extract_full_input_text(focused);
                        CFRelease(focused);
                        CFRelease(appElem);
                        if (full) return full;
                    }
                }
                CFRelease(focused);
            }
            CFRelease(appElem);
        }
    }

    return nil;
}

static NSString *extract_text_with_neighbors(AXUIElementRef elem, pid_t appPid, CGPoint pt) {
    if (!elem || is_secure_element(elem)) return nil;

    // Prioritize full input component content when pointer is on/inside an input or textarea.
    NSString *inputText = find_input_component_text(elem, appPid, pt);
    if (inputText) return inputText;

    NSString *direct = extract_direct_text(elem);
    if (direct) return direct;

    // Inspect immediate children (capped at 12) for container/group elements.
    CFTypeRef childrenRef = NULL;
    if (AXUIElementCopyAttributeValue(elem, kAXChildrenAttribute, &childrenRef) == kAXErrorSuccess && childrenRef) {
        if (CFGetTypeID(childrenRef) == CFArrayGetTypeID()) {
            NSArray *children = (__bridge NSArray *)childrenRef;
            NSMutableArray<NSString *> *parts = [NSMutableArray array];
            NSUInteger limit = MIN(children.count, (NSUInteger)12);
            for (NSUInteger i = 0; i < limit; i++) {
                AXUIElementRef child = (__bridge AXUIElementRef)children[i];
                NSString *t = extract_direct_text(child);
                if (t && ![parts containsObject:t]) {
                    [parts addObject:t];
                }
            }
            if (parts.count > 0) {
                CFRelease(childrenRef);
                return [parts componentsJoinedByString:@"\n"];
            }
        }
        CFRelease(childrenRef);
    }

    // Walk up at most 2 parent levels in case the hit element is a decorative inner node.
    AXUIElementRef current = elem;
    CFRetain(current);
    for (int depth = 0; depth < 2; depth++) {
        CFTypeRef parentRef = NULL;
        if (AXUIElementCopyAttributeValue(current, kAXParentAttribute, &parentRef) != kAXErrorSuccess || !parentRef) {
            break;
        }
        CFRelease(current);
        current = (AXUIElementRef)parentRef;
        if (is_secure_element(current)) {
            CFRelease(current);
            return nil;
        }
        NSString *parentText = extract_direct_text(current);
        if (parentText) {
            CFRelease(current);
            return parentText;
        }
    }
    CFRelease(current);
    return nil;
}

static NSString *run_vision_ocr(CGImageRef image) {
    if (!image) return nil;

    __block NSMutableArray<NSString *> *lines = [NSMutableArray array];
    VNRecognizeTextRequest *request = [[VNRecognizeTextRequest alloc] initWithCompletionHandler:^(VNRequest *req, NSError *err) {
        if (err) return;
        NSArray<VNRecognizedTextObservation *> *obs = req.results;
        NSArray<VNRecognizedTextObservation *> *sorted = [obs sortedArrayUsingComparator:^NSComparisonResult(VNRecognizedTextObservation *a, VNRecognizedTextObservation *b) {
            // Vision origin is bottom-left; higher y means higher on screen.
            if (a.boundingBox.origin.y > b.boundingBox.origin.y + 0.02) return NSOrderedAscending;
            if (a.boundingBox.origin.y < b.boundingBox.origin.y - 0.02) return NSOrderedDescending;
            return a.boundingBox.origin.x < b.boundingBox.origin.x ? NSOrderedAscending : NSOrderedDescending;
        }];
        for (VNRecognizedTextObservation *item in sorted) {
            VNRecognizedText *top = [[item topCandidates:1] firstObject];
            NSString *str = trim_str(top.string);
            if (str) [lines addObject:str];
        }
    }];
    request.recognitionLevel = VNRequestTextRecognitionLevelAccurate;
    request.usesLanguageCorrection = YES;
    request.recognitionLanguages = @[@"vi-VN", @"en-US"];

    VNImageRequestHandler *handler = [[VNImageRequestHandler alloc] initWithCGImage:image options:@{}];
    NSError *performErr = nil;
    [handler performRequests:@[request] error:&performErr];
    if (performErr || lines.count == 0) return nil;
    return [lines componentsJoinedByString:@"\n"];
}

static NSString *ocr_around_point(CGPoint pt) {
    if (!CGPreflightScreenCaptureAccess()) return nil;
    if ([[NSProcessInfo processInfo] isOperatingSystemAtLeastVersion:(NSOperatingSystemVersion){14, 0, 0}]) {
        dispatch_semaphore_t sem = dispatch_semaphore_create(0);
        __block CGImageRef captured = NULL;

        [SCShareableContent getShareableContentExcludingDesktopWindows:NO
                                                  onScreenWindowsOnly:YES
                                                    completionHandler:^(SCShareableContent *content, NSError *err) {
            if (err || !content || content.displays.count == 0) {
                dispatch_semaphore_signal(sem);
                return;
            }

            SCDisplay *targetDisplay = content.displays.firstObject;
            for (SCDisplay *d in content.displays) {
                if (CGRectContainsPoint(d.frame, pt)) {
                    targetDisplay = d;
                    break;
                }
            }

            // Capture a compact 480x180 pt box centered around the cursor for fast OCR.
            CGFloat boxW = 480.0;
            CGFloat boxH = 180.0;
            CGRect frame = targetDisplay.frame;
            CGFloat rx = MAX(frame.origin.x, MIN(pt.x - boxW / 2.0, frame.origin.x + frame.size.width - boxW));
            CGFloat ry = MAX(frame.origin.y, MIN(pt.y - boxH / 2.0, frame.origin.y + frame.size.height - boxH));
            CGRect localRect = CGRectMake(rx - frame.origin.x, ry - frame.origin.y,
                                          MIN(boxW, frame.size.width), MIN(boxH, frame.size.height));

            SCContentFilter *filter = [[SCContentFilter alloc] initWithDisplay:targetDisplay excludingWindows:@[]];
            SCStreamConfiguration *cfg = [[SCStreamConfiguration alloc] init];
            cfg.sourceRect = localRect;
            cfg.width = (size_t)(localRect.size.width * 2.0);
            cfg.height = (size_t)(localRect.size.height * 2.0);
            cfg.showsCursor = NO;

            [SCScreenshotManager captureImageWithFilter:filter
                                          configuration:cfg
                                      completionHandler:^(CGImageRef image, NSError *capErr) {
                if (!capErr && image) {
                    captured = CGImageRetain(image);
                }
                dispatch_semaphore_signal(sem);
            }];
        }];

        dispatch_semaphore_wait(sem, dispatch_time(DISPATCH_TIME_NOW, 2 * NSEC_PER_SEC));
        if (!captured) return nil;
        NSString *text = run_vision_ocr(captured);
        CGImageRelease(captured);
        return text;
    }
    return nil;
}

bool dv_has_screen_recording_permission(void) {
    return CGPreflightScreenCaptureAccess();
}

bool dv_request_screen_recording_permission(void) {
    return CGRequestScreenCaptureAccess();
}

bool dv_request_accessibility_prompt(void) {
    NSDictionary *opts = @{(__bridge id)kAXTrustedCheckOptionPrompt: @YES};
    return AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)opts);
}

void dv_free_cstr(char *ptr) {
    if (ptr) free(ptr);
}

/// Reads text at the current mouse cursor using AXUIElement (with AXManualAccessibility),
/// falling back to ScreenCaptureKit + Apple Vision OCR when no accessibility text is found.
void dv_read_text_at_cursor(
    char **out_text,
    char **out_source,
    char **out_app_id,
    bool *out_needs_accessibility,
    bool *out_needs_screen_recording
) {
    *out_text = NULL;
    *out_source = NULL;
    *out_app_id = NULL;
    *out_needs_accessibility = false;
    *out_needs_screen_recording = false;

    @autoreleasepool {
        CGEventRef ev = CGEventCreate(NULL);
        CGPoint pt = ev ? CGEventGetLocation(ev) : CGPointZero;
        if (ev) CFRelease(ev);

        NSRunningApplication *frontApp = [[NSWorkspace sharedWorkspace] frontmostApplication];
        pid_t selfPid = (pid_t)[[NSProcessInfo processInfo] processIdentifier];
        if (frontApp && frontApp.processIdentifier != selfPid) {
            *out_app_id = dup_nsstring(frontApp.bundleIdentifier);
        }

        if (AXIsProcessTrusted()) {
            if (frontApp && frontApp.processIdentifier != selfPid) {
                enable_ax_for_pid(frontApp.processIdentifier);
            }

            AXUIElementRef sysWide = AXUIElementCreateSystemWide();
            AXUIElementRef elem = NULL;
            AXError err = AXUIElementCopyElementAtPosition(sysWide, (float)pt.x, (float)pt.y, &elem);

            if (err == kAXErrorSuccess && elem) {
                pid_t elemPid = 0;
                if (AXUIElementGetPid(elem, &elemPid) == kAXErrorSuccess && elemPid > 0 && elemPid != selfPid) {
                    NSRunningApplication *targetApp = [NSRunningApplication runningApplicationWithProcessIdentifier:elemPid];
                    if (targetApp && targetApp.bundleIdentifier) {
                        if (*out_app_id) free(*out_app_id);
                        *out_app_id = dup_nsstring(targetApp.bundleIdentifier);
                    }
                    if (!frontApp || elemPid != frontApp.processIdentifier) {
                        enable_ax_for_pid(elemPid);
                        // Re-query once after enabling AXManualAccessibility on a background app.
                        AXUIElementRef refreshed = NULL;
                        if (AXUIElementCopyElementAtPosition(sysWide, (float)pt.x, (float)pt.y, &refreshed) == kAXErrorSuccess && refreshed) {
                            CFRelease(elem);
                            elem = refreshed;
                        }
                    }
                }

                // Never OCR over a secure password field.
                if (is_secure_element(elem)) {
                    CFRelease(elem);
                    CFRelease(sysWide);
                    return;
                }

                NSString *axText = extract_text_with_neighbors(elem, elemPid, pt);
                CFRelease(elem);
                if (axText) {
                    CFRelease(sysWide);
                    *out_text = dup_nsstring(axText);
                    *out_source = strdup("accessibility");
                    return;
                }
            }
            if (sysWide) CFRelease(sysWide);
        } else {
            *out_needs_accessibility = true;
        }

        // Fallback: fast Vision OCR around the cursor.
        if (!CGPreflightScreenCaptureAccess()) {
            *out_needs_screen_recording = true;
            return;
        }

        NSString *ocrText = ocr_around_point(pt);
        if (ocrText) {
            *out_text = dup_nsstring(ocrText);
            *out_source = strdup("ocr");
        }
    }
}
