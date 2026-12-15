# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,955 | 15,747 | 0.8862× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,213 | 23,615 | 0.9406× | 0.95× | ✅ |
| service-health | 16,578 | 18,369 | 0.9025× | 0.91× | ✅ |
| websocket | 7,039 | 8,490 | 0.8291× | 0.82× | ✅ |
| timer | 206,360 | 274,509 | 0.7517× | 0.75185× | ✅ |
| app | 130,178 | 139,529 | 0.9330× | 0.92× | ✅ |
| http2 | 19,299 | 21,457 | 0.8994× | 0.92× | ✅ |
| table | 222,969 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,360 | 0.9891× | 0.98× | ✅ |
| mysql | 50,856 | 51,609 | 0.9854× | 0.97× | ✅ |
| http-client | 34,747 | 37,449 | 0.9279× | 0.9355× | ✅ |
| gzip | 194,708 | 197,583 | 0.9854× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,738 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,620 | 20,399 | 0.9128× | 0.89714× | ✅ |
| https | 106,814 | 109,080 | 0.9792× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,018 | 16,799 | 0.9535× | 0.94295× | ✅ |
| http2-concurrent | 363,062 | 426,768 | 0.8507× | 0.85× | ✅ |
| websocket-64k | 84,986 | 159,972 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,082 | 16,781 | 0.6604× | 0.67314× | ✅ |
| upload | 417,458 | 1,260,397 | 0.3312× | 0.34× | ✅ |
| static | 33,275 | 64,415 | 0.5166× | 0.52× | ✅ |
| client | 19,017 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,222 | 21,497 | 0.9407× | 0.93× | ✅ |
| pgsql | 23,383 | 26,644 | 0.8776× | 0.92× | ✅ |
| sqlite | 23,779 | 25,848 | 0.9200× | 0.92× | ✅ |
| curl | 84,408 | 87,729 | 0.9621× | 0.96× | ✅ |
| dns | 231,317 | 233,730 | 0.9897× | 0.99× | ✅ |
| file | 103,851 | 129,428 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
