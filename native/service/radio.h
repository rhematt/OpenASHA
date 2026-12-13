// SPDX-License-Identifier: MIT
#pragma once

// Synchronous. Zero on success, otherwise a Win32 error. No user data is
// passed across the service boundary. Never call the blocking APIs on the UI
// thread. Join the heartbeat thread before releasing an acquired lease.
int __cdecl oa_radio_check(void);     // Read-only OEM binding and service check.
int __cdecl oa_radio_stranded(void);  // Read-only check for our idle WinUSB binding.
int __cdecl oa_radio_recover(void);   // Restore only. Never starts a playback lease.
int __cdecl oa_radio_start(void);     // Acquire one exclusive lease.
int __cdecl oa_radio_heartbeat(void); // Call every 3 s while the lease is held.
int __cdecl oa_radio_stop(void);      // Stop only our lease and verify restoration.
int __cdecl oa_radio_setup(void);     // Reuse existing setup or ask for elevation.
int __cdecl oa_radio_restore(void);   // Explicit recovery. Never interrupt a lease.
int __cdecl oa_radio_remove(void);    // Remove this preview's idle service only.
