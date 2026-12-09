# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `840cc4d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,052 | 15,796 | 0.8896× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,757 | 0.9113× | 0.91× | ✅ |
| json | 22,287 | 23,633 | 0.9430× | 0.95× | ✅ |
| service-health | 16,644 | 18,355 | 0.9068× | 0.91× | ✅ |
| websocket | 7,029 | 8,502 | 0.8268× | 0.82× | ✅ |
| timer | 206,021 | 327,544 | 0.6290× | 0.63× | ✅ |
| app | 130,434 | 141,496 | 0.9218× | 0.92× | ✅ |
| http2 | 19,967 | 21,351 | 0.9351× | 0.92× | ✅ |
| table | 222,592 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,233 | 101,618 | 0.9076× | 0.9× | ✅ |
| task | 33,025 | 33,414 | 0.9884× | 0.98× | ✅ |
| mysql | 50,774 | 52,074 | 0.9750× | 0.97× | ✅ |
| http-client | 35,611 | 37,709 | 0.9444× | 0.93× | ✅ |
| gzip | 194,471 | 197,420 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,163 | 181,596 | 0.9921× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,925 | 0.9759× | 0.96× | ✅ |
| tcp-eof | 5,173 | 10,362 | 0.4993× | 0.5× | ✅ |
| udp | 7,729 | 8,114 | 0.9526× | 0.95× | ✅ |
| connect | 18,606 | 20,589 | 0.9037× | 0.89× | ✅ |
| https | 106,904 | 109,363 | 0.9775× | 0.98× | ✅ |
| wss | 102,144 | 105,253 | 0.9705× | 0.97× | ✅ |
| atomic | 51,154 | 51,703 | 0.9894× | 0.98× | ✅ |
| process-mode | 16,057 | 17,838 | 0.9002× | 0.89× | ✅ |
| http2-concurrent | 361,191 | 422,113 | 0.8557× | 0.85× | ✅ |
| websocket-64k | 84,971 | 160,011 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,423 | 17,416 | 0.6559× | 0.65× | ✅ |
| upload | 417,586 | 1,260,676 | 0.3312× | 0.34× | ✅ |
| static | 33,280 | 64,800 | 0.5136× | 0.52× | ✅ |
| client | 19,048 | 20,468 | 0.9306× | 0.93× | ✅ |
| socket | 20,262 | 21,785 | 0.9301× | 0.93× | ✅ |
| pgsql | 23,295 | 25,376 | 0.9180× | 0.92× | ✅ |
| sqlite | 23,897 | 25,891 | 0.9230× | 0.92× | ✅ |
| curl | 84,415 | 88,033 | 0.9589× | 0.96× | ✅ |
| dns | 231,466 | 234,703 | 0.9862× | 0.99× | ✅ |
| file | 110,159 | 140,042 | 0.7866× | 0.79× | ✅ |

Geometric mean 0.8397×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
