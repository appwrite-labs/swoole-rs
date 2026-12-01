# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `c92e49d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,986 | 15,792 | 0.8856× | 0.89× | ✅ |
| echo-1k | 17,043 | 18,758 | 0.9085× | 0.91× | ✅ |
| json | 22,306 | 23,699 | 0.9412× | 0.95× | ✅ |
| service-health | 16,585 | 18,349 | 0.9039× | 0.91× | ✅ |
| websocket | 6,937 | 8,499 | 0.8162× | 0.81× | ✅ |
| timer | 205,876 | 328,640 | 0.6264× | 0.63× | ✅ |
| app | 130,645 | 141,699 | 0.9220× | 0.92× | ✅ |
| http2 | 19,972 | 21,365 | 0.9348× | 0.92× | ✅ |
| table | 222,601 | 247,154 | 0.9007× | 0.91× | ✅ |
| channel | 92,178 | 101,626 | 0.9070× | 0.9× | ✅ |
| task | 33,077 | 33,574 | 0.9852× | 0.98× | ✅ |
| mysql | 50,880 | 52,381 | 0.9713× | 0.97× | ✅ |
| http-client | 35,572 | 37,709 | 0.9433× | 0.93× | ✅ |
| gzip | 194,554 | 197,665 | 0.9843× | 0.99× | ✅ |
| websocket-deflate | 180,150 | 181,773 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,835 | 4,945 | 0.9778× | 0.96× | ✅ |
| tcp-eof | 5,288 | 10,385 | 0.5092× | 0.5× | ✅ |
| udp | 7,743 | 8,137 | 0.9516× | 0.95× | ✅ |
| connect | 18,350 | 20,536 | 0.8936× | 0.89× | ✅ |
| https | 106,795 | 109,316 | 0.9769× | 0.98× | ✅ |
| wss | 102,010 | 105,219 | 0.9695× | 0.97× | ✅ |
| atomic | 51,099 | 51,709 | 0.9882× | 0.98× | ✅ |
| process-mode | 15,935 | 17,796 | 0.8954× | 0.89× | ✅ |
| http2-concurrent | 361,763 | 419,418 | 0.8625× | 0.85× | ✅ |
| websocket-64k | 90,243 | 159,938 | 0.5642× | 0.57× | ✅ |
| websocket-fragmented | 11,306 | 17,331 | 0.6524× | 0.65× | ✅ |
| upload | 417,564 | 1,260,680 | 0.3312× | 0.34× | ✅ |
| static | 33,281 | 64,802 | 0.5136× | 0.52× | ✅ |
| client | 18,985 | 20,469 | 0.9275× | 0.93× | ✅ |
| socket | 20,191 | 21,772 | 0.9274× | 0.93× | ✅ |
| pgsql | 23,275 | 25,378 | 0.9171× | 0.92× | ✅ |
| sqlite | 23,865 | 25,929 | 0.9204× | 0.92× | ✅ |
| curl | 84,241 | 88,007 | 0.9572× | 0.96× | ✅ |
| dns | 231,072 | 234,690 | 0.9846× | 0.99× | ✅ |
| file | 110,572 | 140,059 | 0.7895× | 0.79× | ✅ |

Geometric mean 0.8401×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
