# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `e1e4a38` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,955 | 15,796 | 0.8835× | 0.89× | ✅ |
| echo-1k | 17,025 | 18,762 | 0.9074× | 0.91× | ✅ |
| json | 22,277 | 23,703 | 0.9398× | 0.95× | ✅ |
| service-health | 16,562 | 18,353 | 0.9024× | 0.91× | ✅ |
| websocket | 6,902 | 8,498 | 0.8122× | 0.81× | ✅ |
| timer | 206,012 | 328,443 | 0.6272× | 0.63× | ✅ |
| app | 130,319 | 141,716 | 0.9196× | 0.92× | ✅ |
| http2 | 19,856 | 21,365 | 0.9294× | 0.92× | ✅ |
| table | 224,053 | 247,154 | 0.9065× | 0.91× | ✅ |
| channel | 92,095 | 101,626 | 0.9062× | 0.9× | ✅ |
| task | 32,987 | 33,574 | 0.9825× | 0.98× | ✅ |
| mysql | 50,797 | 52,385 | 0.9697× | 0.97× | ✅ |
| http-client | 35,476 | 37,706 | 0.9409× | 0.93× | ✅ |
| gzip | 194,537 | 197,661 | 0.9842× | 0.99× | ✅ |
| websocket-deflate | 180,066 | 181,773 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,815 | 4,945 | 0.9738× | 0.96× | ✅ |
| tcp-eof | 5,264 | 10,388 | 0.5067× | 0.5× | ✅ |
| udp | 7,739 | 8,137 | 0.9512× | 0.95× | ✅ |
| connect | 18,270 | 20,532 | 0.8898× | 0.89× | ✅ |
| https | 106,627 | 109,319 | 0.9754× | 0.98× | ✅ |
| wss | 101,823 | 105,216 | 0.9678× | 0.97× | ✅ |
| atomic | 51,069 | 51,709 | 0.9876× | 0.98× | ✅ |
| process-mode | 15,877 | 17,796 | 0.8922× | 0.89× | ✅ |
| http2-concurrent | 356,466 | 419,420 | 0.8499× | 0.85× | ✅ |
| websocket-64k | 90,198 | 159,938 | 0.5640× | 0.57× | ✅ |
| websocket-fragmented | 12,114 | 17,331 | 0.6990× | 0.7× | ✅ |
| upload | 417,135 | 1,260,680 | 0.3309× | 0.34× | ✅ |
| static | 33,152 | 64,801 | 0.5116× | 0.52× | ✅ |
| client | 18,932 | 20,469 | 0.9249× | 0.93× | ✅ |
| socket | 20,145 | 21,776 | 0.9251× | 0.93× | ✅ |
| pgsql | 23,252 | 25,376 | 0.9163× | 0.92× | ✅ |
| sqlite | 23,815 | 25,929 | 0.9185× | 0.92× | ✅ |
| curl | 84,373 | 87,834 | 0.9606× | 0.97× | ✅ |
| dns | 231,507 | 234,588 | 0.9869× | 0.99× | ✅ |
| file | 109,675 | 140,059 | 0.7831× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
