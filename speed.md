# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `a700aa3` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,212 | 23,609 | 0.9408× | 0.95× | ✅ |
| service-health | 16,579 | 18,372 | 0.9024× | 0.91× | ✅ |
| websocket | 7,035 | 8,489 | 0.8287× | 0.82× | ✅ |
| timer | 206,323 | 274,516 | 0.7516× | 0.75185× | ✅ |
| app | 130,175 | 139,519 | 0.9330× | 0.92× | ✅ |
| http2 | 19,296 | 21,458 | 0.8993× | 0.92× | ✅ |
| table | 222,521 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,856 | 51,618 | 0.9852× | 0.97× | ✅ |
| http-client | 34,705 | 37,449 | 0.9267× | 0.9355× | ✅ |
| gzip | 194,712 | 197,583 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,819 | 109,080 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,046 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,012 | 16,797 | 0.9533× | 0.94295× | ✅ |
| http2-concurrent | 363,522 | 426,575 | 0.8522× | 0.85× | ✅ |
| websocket-64k | 84,987 | 159,967 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,781 | 0.6601× | 0.67314× | ✅ |
| upload | 417,469 | 1,260,389 | 0.3312× | 0.34× | ✅ |
| static | 33,351 | 64,491 | 0.5171× | 0.52× | ✅ |
| client | 19,016 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,227 | 21,498 | 0.9409× | 0.93× | ✅ |
| pgsql | 23,383 | 26,643 | 0.8776× | 0.92× | ✅ |
| sqlite | 23,779 | 25,848 | 0.9200× | 0.92× | ✅ |
| curl | 84,367 | 87,774 | 0.9612× | 0.96× | ✅ |
| dns | 231,440 | 233,905 | 0.9895× | 0.99× | ✅ |
| file | 103,831 | 129,429 | 0.8022× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
