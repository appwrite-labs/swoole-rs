# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `a700aa3` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,208 | 23,609 | 0.9407× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,035 | 8,485 | 0.8290× | 0.82× | ✅ |
| timer | 206,328 | 274,514 | 0.7516× | 0.75185× | ✅ |
| app | 130,167 | 139,520 | 0.9330× | 0.92× | ✅ |
| http2 | 19,284 | 21,461 | 0.8986× | 0.92× | ✅ |
| table | 222,521 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,865 | 51,615 | 0.9855× | 0.97× | ✅ |
| http-client | 34,737 | 37,447 | 0.9276× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,395 | 0.9132× | 0.89714× | ✅ |
| https | 106,814 | 109,080 | 0.9792× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,077 | 51,698 | 0.9880× | 0.98× | ✅ |
| process-mode | 16,012 | 16,804 | 0.9529× | 0.94295× | ✅ |
| http2-concurrent | 362,729 | 426,768 | 0.8499× | 0.85× | ✅ |
| websocket-64k | 84,991 | 159,971 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,784 | 0.6600× | 0.67314× | ✅ |
| upload | 417,472 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,358 | 64,498 | 0.5172× | 0.52× | ✅ |
| client | 19,012 | 20,189 | 0.9417× | 0.93× | ✅ |
| socket | 20,228 | 21,497 | 0.9409× | 0.93× | ✅ |
| pgsql | 23,382 | 26,652 | 0.8773× | 0.92× | ✅ |
| sqlite | 23,779 | 25,857 | 0.9196× | 0.92× | ✅ |
| curl | 84,303 | 87,704 | 0.9612× | 0.96× | ✅ |
| dns | 231,435 | 234,193 | 0.9882× | 0.99× | ✅ |
| file | 103,841 | 129,440 | 0.8022× | 0.79× | ✅ |

Geometric mean 0.8451×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
