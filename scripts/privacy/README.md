# Mask outgoing connection type

This patch is specific to the official `libssbu_pia_manager.nro` v1.3.0 from
https://github.com/project-ultelier/ssbu-pia-interface/releases/tag/v1.3.0.
It modifies the separate manager binary; rebuilding Online Deluxe alone does
not apply this change.

Download that release asset, then run:

```sh
python3 scripts/privacy/patch_connection_type.py /path/to/original/libssbu_pia_manager.nro sdcard/atmosphere/contents/01006A800016E000/romfs/skyline/plugins/libssbu_pia_manager.nro
```

With Smash closed, replace the manager in
`atmosphere/contents/01006A800016E000/romfs/skyline/plugins/` with the resulting
`libssbu_pia_manager.nro`. Keep the original outside the plugins directory for
rollback. Use one manager NRO, not both copies. On an emulator, this path is
relative to its virtual SD card. Restart Smash after replacement.

## What changes

Inspection of the v1.3.0 AArch64 binary found:

- The outgoing `encrypt_pia_packet` hook passes direction `1` to the packet
  handler at `0x28f4`; the incoming hook passes direction `0`.
- In the outgoing announcement branch, `0x2ca8` writes marker `0x45`;
  `0x2cac` calls a helper that queries `nn::nifm::GetInternetConnectionStatus`;
  `0x2cb0` loads the interface type; `0x2cc0` writes that type into the packet.
- At `0x2cc0`, `68 d2 1a 38` (`sturb w8, [x19, #-0x53]`) is replaced with
  `7f d2 1a 38` (`sturb wzr, [x19, #-0x53]`), writing zero instead.
- The incoming branch at `0x36dc` checks the announcement marker, reads the
  interface byte at `0x36e8`, and maps values other than `1` and `2` to zero
  (`NetworkInterfaceType::Invalid`). Online Deluxe displays no interface suffix
  for that value.

The patch leaves the announcement marker, packet size, station identity, custom
data callbacks, and the rest of the binary unchanged. It does not hide your
presence, name, IP address, or measured connection quality. It targets the explicit
interface field understood by this manager; other implementations may behave
differently.

The patcher verifies the entire original file's SHA-256 before writing a separate
output and refuses other versions or an existing output file. The binary change
was checked by disassembly, an exact byte comparison, and instruction emulation
for interface values 0, 1, 2, 3, and 255. Emulation confirmed that neighboring
memory and source registers remain unchanged. In-game behavior and
retention of every feature still need verification with two consoles; they are
not guaranteed by static inspection.

For verification, connect to a second player using an unmodified v1.3.0 manager.
Check that they see your ping without `[Wifi]` or `[Wired]`, that you still see
their connection information, and that gameplay and the features you use work.
Reconnect after switching interface types to check both cases.

The existing removal of `send_pia_data_hook` in this checkout is independent of
this patch. This patch does not restore sharing of latency/render settings.
