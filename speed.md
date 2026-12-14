# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `479fe11` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8857× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,208 | 23,609 | 0.9407× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,040 | 8,487 | 0.8296× | 0.82× | ✅ |
| timer | 206,296 | 274,580 | 0.7513× | 0.75185× | ✅ |
| app | 130,150 | 139,498 | 0.9330× | 0.92× | ✅ |
| http2 | 19,300 | 21,461 | 0.8993× | 0.92× | ✅ |
| table | 222,521 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,356 | 0.9893× | 0.98× | ✅ |
| mysql | 50,855 | 51,606 | 0.9855× | 0.97× | ✅ |
| http-client | 34,752 | 37,450 | 0.9280× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,620 | 20,399 | 0.9128× | 0.89714× | ✅ |
| https | 106,819 | 109,084 | 0.9792× | 0.98× | ✅ |
| wss | 102,158 | 105,046 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,802 | 0.9530× | 0.94295× | ✅ |
| http2-concurrent | 362,594 | 426,763 | 0.8496× | 0.85× | ✅ |
| websocket-64k | 84,992 | 159,967 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,781 | 0.6601× | 0.67314× | ✅ |
| upload | 417,472 | 1,260,393 | 0.3312× | 0.34× | ✅ |
| static | 33,329 | 64,440 | 0.5172× | 0.52× | ✅ |
| client | 19,017 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,228 | 21,497 | 0.9409× | 0.93× | ✅ |
| pgsql | 23,382 | 26,642 | 0.8776× | 0.92× | ✅ |
| sqlite | 23,779 | 25,848 | 0.9200× | 0.92× | ✅ |
| curl | 84,291 | 87,702 | 0.9611× | 0.96× | ✅ |
| dns | 231,604 | 233,714 | 0.9910× | 0.99× | ✅ |
| file | 103,848 | 129,436 | 0.8023× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
