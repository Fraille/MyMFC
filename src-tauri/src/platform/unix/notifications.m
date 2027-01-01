#import <AppKit/AppKit.h>

// A minimized NSWindow need not resize. Observe only the main window, never a payment sheet.
void mymfc_observe_minimize(void *window, void (*callback)(void)) {
    [NSNotificationCenter.defaultCenter addObserverForName:NSWindowDidMiniaturizeNotification
        object:(__bridge NSWindow *)window queue:NSOperationQueue.mainQueue
        usingBlock:^(NSNotification *note) { (void)note; callback(); }];
}

// The notification center holds a weak delegate. Keep it alive until process exit.
#import <UserNotifications/UserNotifications.h>

@interface MyMFCAlerts : NSObject <UNUserNotificationCenterDelegate>
@property(nonatomic) void (*openApp)(void);
@end

@implementation MyMFCAlerts
- (void)userNotificationCenter:(UNUserNotificationCenter *)center
       willPresentNotification:(UNNotification *)notification
         withCompletionHandler:(void (^)(UNNotificationPresentationOptions))complete {
    complete(UNNotificationPresentationOptionBanner | UNNotificationPresentationOptionList);
}

- (void)userNotificationCenter:(UNUserNotificationCenter *)center
 didReceiveNotificationResponse:(UNNotificationResponse *)response
          withCompletionHandler:(void (^)(void))complete {
    if ([response.actionIdentifier isEqualToString:UNNotificationDefaultActionIdentifier]) {
        dispatch_async(dispatch_get_main_queue(), ^{ self.openApp(); });
    }
    complete();
}
@end

static MyMFCAlerts *delegate;
void mymfc_init_alerts(void (*openApp)(void)) {
    // Bare development executables have no notification identity.
    if (![NSBundle.mainBundle.bundleURL.pathExtension isEqualToString:@"app"] ||
        !NSBundle.mainBundle.bundleIdentifier.length) return;
    delegate = [MyMFCAlerts new];
    delegate.openApp = openApp;
    UNUserNotificationCenter.currentNotificationCenter.delegate = delegate;
}

// Called only on background workers. Blocks retain their state after timeout.
// Keep this protocol in sync with mac_desktop.rs.
int mymfc_notification_status(void) {
    @autoreleasepool {
        if (!delegate) return -2;
        dispatch_semaphore_t done = dispatch_semaphore_create(0);
        __block int result = -1;
        [UNUserNotificationCenter.currentNotificationCenter
            getNotificationSettingsWithCompletionHandler:^(UNNotificationSettings *settings) {
                if (settings) {
                    switch (settings.authorizationStatus) {
                        case UNAuthorizationStatusNotDetermined: result = 0; break;
                        case UNAuthorizationStatusDenied: result = 1; break;
                        case UNAuthorizationStatusAuthorized:
                        case UNAuthorizationStatusProvisional:
                            result = (settings.alertSetting == UNNotificationSettingEnabled &&
                                      settings.alertStyle != UNAlertStyleNone) ? 2 : 3;
                            break;
                        default: break;
                    }
                }
                dispatch_semaphore_signal(done);
            }];
        if (dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 5 * NSEC_PER_SEC))) return -1;
        return result;
    }
}

bool mymfc_authorize(void) {
    @autoreleasepool {
        if (!delegate) return false;
        dispatch_semaphore_t done = dispatch_semaphore_create(0);
        __block BOOL allowed = NO;
        [UNUserNotificationCenter.currentNotificationCenter
            requestAuthorizationWithOptions:UNAuthorizationOptionAlert
            completionHandler:^(BOOL granted, NSError *error) {
                allowed = granted && !error;
                dispatch_semaphore_signal(done);
            }];
        return dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 60 * NSEC_PER_SEC)) == 0 && allowed;
    }
}

bool mymfc_alert(const char *title, const char *body) {
    @autoreleasepool {
        if (!delegate) return false;
        UNMutableNotificationContent *content = [UNMutableNotificationContent new];
        content.title = [NSString stringWithUTF8String:title];
        content.body = [NSString stringWithUTF8String:body];
        UNNotificationRequest *request = [UNNotificationRequest
            requestWithIdentifier:NSUUID.UUID.UUIDString content:content trigger:nil];
        dispatch_semaphore_t done = dispatch_semaphore_create(0);
        __block BOOL accepted = NO;
        [UNUserNotificationCenter.currentNotificationCenter addNotificationRequest:request
            withCompletionHandler:^(NSError *error) {
                accepted = !error;
                dispatch_semaphore_signal(done);
            }];
        return dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 10 * NSEC_PER_SEC)) == 0 && accepted;
    }
}
