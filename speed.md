# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `392c6bf` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,031 | 15,792 | 0.8885× | 0.89× | ✅ |
| echo-1k | 17,080 | 18,762 | 0.9104× | 0.91× | ✅ |
| json | 22,339 | 23,703 | 0.9425× | 0.95× | ✅ |
| service-health | 16,618 | 18,353 | 0.9055× | 0.91× | ✅ |
| websocket | 6,997 | 8,502 | 0.8230× | 0.81× | ✅ |
| timer | 205,985 | 328,321 | 0.6274× | 0.63× | ✅ |
| app | 131,015 | 141,680 | 0.9247× | 0.92× | ✅ |
| http2 | 19,940 | 21,364 | 0.9333× | 0.92× | ✅ |
| table | 224,174 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,215 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,113 | 33,574 | 0.9863× | 0.98× | ✅ |
| mysql | 50,915 | 52,385 | 0.9719× | 0.97× | ✅ |
| http-client | 35,582 | 37,707 | 0.9437× | 0.93× | ✅ |
| gzip | 194,577 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,118 | 181,773 | 0.9909× | 0.99× | ✅ |
| tcp-length | 4,815 | 4,948 | 0.9732× | 0.96× | ✅ |
| tcp-eof | 5,287 | 10,388 | 0.5090× | 0.5× | ✅ |
| udp | 7,739 | 8,136 | 0.9512× | 0.95× | ✅ |
| connect | 18,622 | 20,536 | 0.9068× | 0.89× | ✅ |
| https | 106,870 | 109,319 | 0.9776× | 0.98× | ✅ |
| wss | 102,082 | 105,206 | 0.9703× | 0.97× | ✅ |
| atomic | 51,136 | 51,709 | 0.9889× | 0.98× | ✅ |
| process-mode | 16,014 | 17,792 | 0.9001× | 0.89× | ✅ |
| http2-concurrent | 358,449 | 419,425 | 0.8546× | 0.85× | ✅ |
| websocket-64k | 90,287 | 159,942 | 0.5645× | 0.57× | ✅ |
| websocket-fragmented | 11,371 | 17,331 | 0.6561× | 0.65× | ✅ |
| upload | 417,609 | 1,260,680 | 0.3313× | 0.34× | ✅ |
| static | 33,368 | 64,802 | 0.5149× | 0.52× | ✅ |
| client | 19,022 | 20,469 | 0.9293× | 0.93× | ✅ |
| socket | 20,232 | 21,772 | 0.9293× | 0.93× | ✅ |
| pgsql | 23,311 | 25,377 | 0.9186× | 0.92× | ✅ |
| sqlite | 23,953 | 25,914 | 0.9243× | 0.92× | ✅ |
| curl | 84,310 | 88,009 | 0.9580× | 0.96× | ✅ |
| dns | 231,292 | 234,720 | 0.9854× | 0.99× | ✅ |
| file | 111,812 | 140,059 | 0.7983× | 0.79× | ✅ |

Geometric mean 0.8417×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
