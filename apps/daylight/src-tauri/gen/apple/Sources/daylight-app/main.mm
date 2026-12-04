#import <Foundation/Foundation.h>
#include <stdlib.h>
#include "bindings/bindings.h"

int main(int argc, char * argv[]) {
	// "Check this" (NORTH_STAR §A11 item 4): the DaylightShare extension drops
	// shared images in the App Group container. Rust cannot call
	// containerURLForSecurityApplicationGroupIdentifier: without unsafe FFI
	// (forbidden in the shell), so resolve it here, before Rust starts, and
	// hand the path over in DAYLIGHT_SHARE_INBOX (src-tauri/src/share.rs).
	// Hand-edited after `cargo tauri ios init`; re-apply if gen/apple is
	// regenerated. SEAM: docs/ARCHITECTURE.md §7 S-44.
	@autoreleasepool {
		NSURL *group = [[NSFileManager defaultManager]
			containerURLForSecurityApplicationGroupIdentifier:@"group.press.daylight.app"];
		if (group != nil) {
			NSURL *inbox = [group URLByAppendingPathComponent:@"Shared/inbox" isDirectory:YES];
			setenv("DAYLIGHT_SHARE_INBOX", inbox.fileSystemRepresentation, 1);
		}
	}
	// Keep the embedded x0xd's agent keys and API token out of device
	// backups: x0xd writes them unencrypted under its instance directory.
	// Marking the directory before Rust starts covers everything x0xd later
	// writes inside it. Both the shell's base (app data dir, `x0x-daylight`)
	// and x0xd's own default base are covered. Hand-edited after
	// `cargo tauri ios init`; re-apply if gen/apple is regenerated.
	// SEAM: docs/ARCHITECTURE.md §7 S-58 (confirm on a physical device).
	@autoreleasepool {
		NSFileManager *fm = [NSFileManager defaultManager];
		NSURL *support = [[fm URLsForDirectory:NSApplicationSupportDirectory
		                             inDomains:NSUserDomainMask] firstObject];
		if (support != nil) {
			NSString *appDir = [[NSBundle mainBundle] bundleIdentifier] ?: @"press.daylight.app";
			NSArray<NSURL *> *dirs = @[
				[[support URLByAppendingPathComponent:appDir isDirectory:YES]
					URLByAppendingPathComponent:@"x0x-daylight" isDirectory:YES],
				[support URLByAppendingPathComponent:@"x0x-daylight" isDirectory:YES],
			];
			for (NSURL *dir in dirs) {
				[fm createDirectoryAtURL:dir withIntermediateDirectories:YES attributes:nil error:nil];
				NSError *err = nil;
				if (![dir setResourceValue:@YES forKey:NSURLIsExcludedFromBackupKey error:&err]) {
					NSLog(@"daylight: could not exclude %@ from backup: %@", dir.path, err);
				}
			}
		}
	}
	ffi::start_app();
	return 0;
}
