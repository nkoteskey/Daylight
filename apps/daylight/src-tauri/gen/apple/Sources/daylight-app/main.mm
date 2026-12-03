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
	ffi::start_app();
	return 0;
}
