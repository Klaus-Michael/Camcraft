## #8396 - Vulkan before Direct3D 12 for an integrated AMD adapter

**What was decided.** On Windows, an integrated AMD adapter (PCI vendor
`0x1002`, device type integrated) is tried on Vulkan, then Direct3D 12,
then GL. Every other adapter keeps the platform native backend first.
An explicit `--gpu-backend` or `CAMCRAFT_GPU_BACKEND` is unchanged: that
flag is its own attempt, before this order.

**Why.** A Ryzen 3 5400U with integrated graphics blacks the screen on
Direct3D 12 and runs with `--gpu-backend vulkan`. Direct3D 12 stays first
for a discrete card and for the hybrid laptop of #74. Those cards still
present through DXGI without a Vulkan cross-adapter blit.

**Dropped.** A remembered lost device, and a Settings control for the
backend. Those stay open on #8396 (points 2 and 3). A switch that would
also put Vulkan first on a discrete AMD card was dropped. An adapter
whose vendor id is missing keeps the native order.

**Cost to change later.** One rank function, its test, and the first
option on the Windows troubleshooting page.
