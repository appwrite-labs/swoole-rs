# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8857× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,208 | 23,618 | 0.9403× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,035 | 8,485 | 0.8291× | 0.82× | ✅ |
| timer | 206,260 | 274,477 | 0.7515× | 0.75185× | ✅ |
| app | 130,161 | 139,521 | 0.9329× | 0.92× | ✅ |
| http2 | 19,297 | 21,459 | 0.8992× | 0.92× | ✅ |
| table | 223,481 | 245,931 | 0.9087× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,998 | 33,351 | 0.9894× | 0.98× | ✅ |
| mysql | 50,853 | 51,617 | 0.9852× | 0.97× | ✅ |
| http-client | 34,701 | 37,449 | 0.9266× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,164 | 0.9477× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,819 | 109,080 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,695 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,018 | 16,799 | 0.9535× | 0.94295× | ✅ |
| http2-concurrent | 363,113 | 426,768 | 0.8508× | 0.85× | ✅ |
| websocket-64k | 84,987 | 159,955 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,081 | 16,768 | 0.6608× | 0.67314× | ✅ |
| upload | 417,469 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,490 | 64,651 | 0.5180× | 0.52× | ✅ |
| client | 19,017 | 20,186 | 0.9421× | 0.93× | ✅ |
| socket | 20,222 | 21,497 | 0.9407× | 0.93× | ✅ |
| pgsql | 23,390 | 26,651 | 0.8776× | 0.92× | ✅ |
| sqlite | 23,788 | 25,857 | 0.9200× | 0.92× | ✅ |
| curl | 84,389 | 87,718 | 0.9620× | 0.96× | ✅ |
| dns | 231,372 | 233,873 | 0.9893× | 0.99× | ✅ |
| file | 103,944 | 129,525 | 0.8025× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
