# Shared release tools SHA-256 comparison

Date: 2026-09-12
Tool version: 1.0.0

`TASTEDEV/sources/v1.0/tools/cross-platform-release` and `TASTEGEO/sources/v1.0/tools/cross-platform-release` were compared byte-for-byte.

| File | TASTEDEV SHA-256 | TASTEGEO SHA-256 | Equal |
|---|---|---|---|
| `Build-LinuxPackageSet.sh` | `10e31bed1b523ea1d66ab0975c3d03be4277d0323f191f00a11d53c7f7060c80` | `10e31bed1b523ea1d66ab0975c3d03be4277d0323f191f00a11d53c7f7060c80` | yes |
| `Build-RustLinuxPackageSet.ps1` | `2cf4521d33f09f0fed83ea9e49f116ef3a966fa570bf31ad675465fdc03bb22d` | `2cf4521d33f09f0fed83ea9e49f116ef3a966fa570bf31ad675465fdc03bb22d` | yes |
| `Build-RustWindowsPackageSet.ps1` | `eebf96163a8a1843c16640d1a9f7b76cf2828de996c17992d880ee9ec9a93a2a` | `eebf96163a8a1843c16640d1a9f7b76cf2828de996c17992d880ee9ec9a93a2a` | yes |
| `Build-WindowsPackageSet.ps1` | `7c369230b85af37ed0dd34d64242a7b0f8b79b81e9eb6c3b04fb94a81370c62c` | `7c369230b85af37ed0dd34d64242a7b0f8b79b81e9eb6c3b04fb94a81370c62c` | yes |
| `Invoke-AzureAuthenticodeSigning.ps1` | `ee2393bebb42bcdaa34fc390fd60e6fa8d90ad7a511f57a14b2082f2adf3cbde` | `ee2393bebb42bcdaa34fc390fd60e6fa8d90ad7a511f57a14b2082f2adf3cbde` | yes |
| `Invoke-LocalWebsitePromotion.ps1` | `e5a716287cbe3625069f632f2ed7d7668d776df276b60fbe92b279d4d9520bb9` | `e5a716287cbe3625069f632f2ed7d7668d776df276b60fbe92b279d4d9520bb9` | yes |
| `Invoke-ProductRelease.ps1` | `c237f96599004f8c4f5a84dc24f4f88344f6e2cc4d78c4daec5809841dae8bf7` | `c237f96599004f8c4f5a84dc24f4f88344f6e2cc4d78c4daec5809841dae8bf7` | yes |
| `Invoke-ReleasePortfolio.ps1` | `b7ddbfdff2355ebbcf875f54876c58a06ef654094f89523d525b5b3668b77092` | `b7ddbfdff2355ebbcf875f54876c58a06ef654094f89523d525b5b3668b77092` | yes |
| `Invoke-RustDesktopProductRelease.ps1` | `024c1559b6615584c4a368f86fdc73b8385744f052dd16aa6fb8c2a1eb3fb21f` | `024c1559b6615584c4a368f86fdc73b8385744f052dd16aa6fb8c2a1eb3fb21f` | yes |
| `New-ProductReleaseConfig.ps1` | `27dc73b350b0f0c702fd1451dfc0f3ecacf21ba4b386eeeee5747f3eabcdb5ba` | `27dc73b350b0f0c702fd1451dfc0f3ecacf21ba4b386eeeee5747f3eabcdb5ba` | yes |
| `New-ReleasePipelineConfig.ps1` | `a55083ea26892d66807fc12d17f0862977c4379bc3d5994dedc4354ab4f90c7d` | `a55083ea26892d66807fc12d17f0862977c4379bc3d5994dedc4354ab4f90c7d` | yes |
| `New-SshDetachedSignature.ps1` | `2a4934d22b74fef7463250a602d9d1fccaa307bdd2a99b0770735300aa4b2256` | `2a4934d22b74fef7463250a602d9d1fccaa307bdd2a99b0770735300aa4b2256` | yes |
| `New-WindowsReleaseConfig.ps1` | `2de284db6b910a36e32d3324681290034a7f29a65a4a8ac2647f31f321a85c1b` | `2de284db6b910a36e32d3324681290034a7f29a65a4a8ac2647f31f321a85c1b` | yes |
| `Prepare-WindowsProductRelease.ps1` | `fef69d3ef42fbf2bbd98f8a3b69a8774f8bc491f58344f36660d995e0fb8e453` | `fef69d3ef42fbf2bbd98f8a3b69a8774f8bc491f58344f36660d995e0fb8e453` | yes |
| `Publish-LocalWebsitePromotion.ps1` | `33edb51d070e3c8b904a9ba6c1ce6979f97e663964d7a56dd3c2d806e04f9b5f` | `33edb51d070e3c8b904a9ba6c1ce6979f97e663964d7a56dd3c2d806e04f9b5f` | yes |
| `Publish-ProductRelease.ps1` | `c04a13d36909d749c76e7a053e1816ec07204e6f22c3d26348e6428523f16ebd` | `c04a13d36909d749c76e7a053e1816ec07204e6f22c3d26348e6428523f16ebd` | yes |
| `Publish-ProductWebsitePromotion.ps1` | `eb90ed59a608e8b3f6878d172c8ee04c4fdb3636c174f9170e8bc012b73efaad` | `eb90ed59a608e8b3f6878d172c8ee04c4fdb3636c174f9170e8bc012b73efaad` | yes |
| `Test-AzureAuthenticodeSigning.ps1` | `b67661200608e270cde23315c23b4e3598477125436aa763b496910478245995` | `b67661200608e270cde23315c23b4e3598477125436aa763b496910478245995` | yes |
| `Test-ProductReleaseReadiness.ps1` | `266b886bb989f3390c170882da1ee91aabecf87dc633efdc2a51876a75ba387f` | `266b886bb989f3390c170882da1ee91aabecf87dc633efdc2a51876a75ba387f` | yes |
| `Test-ReleaseOrchestrationContract.ps1` | `7e39091c93c3d01ccde74437c18aeafa9bc6a5670ca152817ac8ed1c4c76b75c` | `7e39091c93c3d01ccde74437c18aeafa9bc6a5670ca152817ac8ed1c4c76b75c` | yes |
| `Test-ReleaseToolIntegrity.ps1` | `6a8ec636453aa18b2591774b18c6c2ae4ecd64ba17f913b513457d4332f17b46` | `6a8ec636453aa18b2591774b18c6c2ae4ecd64ba17f913b513457d4332f17b46` | yes |
| `Test-SshDetachedSignature.ps1` | `475374a1700e61a2a1a45f2ea50aad52cd0b21fc8896c459bcf7d623139ac425` | `475374a1700e61a2a1a45f2ea50aad52cd0b21fc8896c459bcf7d623139ac425` | yes |
| `package-linux-directory.sh` | `862ba7ab789a2dddc6061357bfb2984ef956d660bac6e367421f57c2de7a7fce` | `862ba7ab789a2dddc6061357bfb2984ef956d660bac6e367421f57c2de7a7fce` | yes |
| `product-catalog.schema.json` | `02a24ff5ad1b45ed4b131d704669b348f181363bf056054220e838a83d21a4c2` | `02a24ff5ad1b45ed4b131d704669b348f181363bf056054220e838a83d21a4c2` | yes |
| `release-desktop.schema.json` | `33b7a3c1c1d5aa252fb4bf577a55369c3ce6591bcd78b1cf93c84f776be13f53` | `33b7a3c1c1d5aa252fb4bf577a55369c3ce6591bcd78b1cf93c84f776be13f53` | yes |
| `release-pipeline.schema.json` | `e52f8b842488ec0f3734dec6c18b92448e7fd84c02f95344bc8950d9d67d4d58` | `e52f8b842488ec0f3734dec6c18b92448e7fd84c02f95344bc8950d9d67d4d58` | yes |
| `release-product.schema.json` | `3682fef5d756697b1c2a5611cc10d005c43ab02d526185c0ac7eee8fd9d6e4d8` | `3682fef5d756697b1c2a5611cc10d005c43ab02d526185c0ac7eee8fd9d6e4d8` | yes |
| `release-readiness.schema.json` | `398652398f9d5a337a62afd75619e74dd2018ad0177331cda3c85227e3b0db9f` | `398652398f9d5a337a62afd75619e74dd2018ad0177331cda3c85227e3b0db9f` | yes |
| `release-tools.manifest.json` | `836a18f0202ab6671da372965c080e9d56e76af5821dc42aa88d6ea57ee449c7` | `836a18f0202ab6671da372965c080e9d56e76af5821dc42aa88d6ea57ee449c7` | yes |
| `website-promotion.schema.json` | `13994dd944124620a0740f043e38fc6b611a241a24a4f2fe6ab2219b1c594188` | `13994dd944124620a0740f043e38fc6b611a241a24a4f2fe6ab2219b1c594188` | yes |
| `windows-release.schema.json` | `14307a877b0abf59a189078fa701592d56fb7743e0f6f16cc54c95fd410d2bd0` | `14307a877b0abf59a189078fa701592d56fb7743e0f6f16cc54c95fd410d2bd0` | yes |

Scope: shared PowerShell, shell, JSON Schema execution files, and the versioned manifest. Product catalogs and product JSON configuration remain outside shared execution code.
