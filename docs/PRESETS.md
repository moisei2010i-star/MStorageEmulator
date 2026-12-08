# Drive presets

The HDD and SSD catalogs provide starting configurations for experiments. HDD names describe generic classes such as laptop, NAS and server. Their sizes, geometry, mechanics and timing are model inputs. The catalogs use text only.

## SSD model names and sources

SSD profiles named after commercial drives use model names as references. The `source` field in [the catalog](../gui/SsdPresets.js) links to the product or manufacturer family. The SSD wizard can open that link.

| Profiles | Manufacturer reference |
| --- | --- |
| Micron 5400 PRO and 5400 MAX | [5400 SATA family and part catalog](https://www.micron.com/products/storage/ssd/data-center-ssd/5400-sata-ssd/part-catalog) |
| Micron 7450, 7500 and 9550 PRO | [7450 NVMe](https://www.micron.com/products/storage/ssd/data-center-ssd/7450-ssd), [7500 NVMe](https://www.micron.com/products/storage/ssd/data-center-ssd/7500-ssd), [9550 NVMe](https://www.micron.com/products/storage/ssd/data-center-ssd/9550-ssd) |
| Kingston A400, NV2, NV3, KC3000 and FURY Renegade | [Kingston SSD family](https://www.kingston.com/en/ssd) |
| Samsung SATA and NVMe profiles | [Samsung storage family](https://semiconductor.samsung.com/consumer-storage/) |
| Crucial BX500, MX500, P3, P3 Plus, T500, T700 and T705 | [Crucial SSD family](https://www.crucial.com/products/ssd) |
| WD Green, WD Blue and WD_BLACK profiles | [SanDisk SSD catalog](https://www.sandisk.com/products/ssd) |
| Solidigm P41 Plus and SK hynix Gold P31 / Platinum P41 | [Solidigm client drives](https://www.solidigm.com/products/client.html), [SK hynix SSD family](https://ssd.skhynix.com/) |
| ADATA SU650/SU800, LEGEND and XPG profiles | [ADATA SSD family](https://www.adata.com/en/consumer/category/ssds/), [XPG SSD family](https://www.xpg.com/en/category/list/ssds/103) |

The Micron model-level pages identify the interface families. Some other manufacturer pages redirect to a regional catalog or restrict automated access. Treat those links as references for the product names and families. When NAND composition varies by capacity or hardware revision, the preset represents one explicit assumption.

## Approximate parameters

- NAND channel and chip counts, physical page and erase-block topology, read/program/erase latencies, P/E cycles, and thermal constants are **educational estimates**. They can differ from unit to unit and from published device-level measurements.
- Interface settings limit modeled I/O throughput over NBD. They do not reproduce the manufacturer's measured throughput, firmware, NVMe queues, caching, or power-loss protection.
- Published TBW measures host writes under a rating methodology. The emulator's P/E limit counts erase cycles per modeled NAND block.
- Select capacity independently from the reference model. Generic SLC and PLC scenarios and unbranded profiles use fictional configurations.

The equivalent Russian model documentation is available in [docs/SSD.md](SSD.md).
