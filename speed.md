# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b672d0f` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,905 | 15,796 | 0.8803× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,757 | 0.9045× | 0.91× | ✅ |
| json | 22,147 | 23,633 | 0.9371× | 0.95× | ✅ |
| service-health | 16,502 | 18,355 | 0.8991× | 0.91× | ✅ |
| websocket | 7,001 | 8,498 | 0.8239× | 0.82× | ✅ |
| timer | 205,993 | 327,606 | 0.6288× | 0.63× | ✅ |
| app | 130,118 | 141,236 | 0.9213× | 0.92× | ✅ |
| http2 | 19,995 | 21,350 | 0.9365× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,618 | 0.9059× | 0.9× | ✅ |
| task | 32,927 | 33,520 | 0.9823× | 0.98× | ✅ |
| mysql | 50,717 | 52,293 | 0.9699× | 0.97× | ✅ |
| http-client | 35,547 | 37,704 | 0.9428× | 0.93× | ✅ |
| gzip | 194,678 | 197,661 | 0.9849× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,773 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,397 | 0.4971× | 0.5× | ✅ |
| udp | 7,734 | 8,136 | 0.9506× | 0.95× | ✅ |
| connect | 18,604 | 20,593 | 0.9034× | 0.89× | ✅ |
| https | 106,750 | 109,371 | 0.9760× | 0.98× | ✅ |
| wss | 102,112 | 105,243 | 0.9703× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,904 | 17,835 | 0.8917× | 0.89× | ✅ |
| http2-concurrent | 359,626 | 422,102 | 0.8520× | 0.85× | ✅ |
| websocket-64k | 84,932 | 160,000 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,335 | 17,411 | 0.6510× | 0.65× | ✅ |
| upload | 417,446 | 1,260,675 | 0.3311× | 0.34× | ✅ |
| static | 33,261 | 64,767 | 0.5135× | 0.52× | ✅ |
| client | 18,913 | 20,464 | 0.9242× | 0.93× | ✅ |
| socket | 20,112 | 21,774 | 0.9237× | 0.93× | ✅ |
| pgsql | 23,185 | 25,410 | 0.9124× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,219 | 87,877 | 0.9584× | 0.96× | ✅ |
| dns | 230,847 | 234,253 | 0.9855× | 0.99× | ✅ |
| file | 104,103 | 134,262 | 0.7754× | 0.79× | ✅ |

Geometric mean 0.8366×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
