# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `dce1564` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,900 | 15,796 | 0.8800× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,757 | 0.9045× | 0.91× | ✅ |
| json | 22,149 | 23,633 | 0.9372× | 0.95× | ✅ |
| service-health | 16,502 | 18,355 | 0.8991× | 0.91× | ✅ |
| websocket | 7,001 | 8,505 | 0.8232× | 0.82× | ✅ |
| timer | 205,958 | 327,771 | 0.6284× | 0.63× | ✅ |
| app | 130,119 | 141,501 | 0.9196× | 0.92× | ✅ |
| http2 | 19,996 | 21,351 | 0.9365× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,618 | 0.9059× | 0.9× | ✅ |
| task | 32,927 | 33,520 | 0.9823× | 0.98× | ✅ |
| mysql | 50,720 | 52,291 | 0.9700× | 0.97× | ✅ |
| http-client | 35,539 | 37,713 | 0.9424× | 0.93× | ✅ |
| gzip | 194,670 | 197,661 | 0.9849× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,773 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,388 | 0.4975× | 0.5× | ✅ |
| udp | 7,725 | 8,137 | 0.9495× | 0.95× | ✅ |
| connect | 18,604 | 20,593 | 0.9034× | 0.89× | ✅ |
| https | 106,746 | 109,361 | 0.9761× | 0.98× | ✅ |
| wss | 102,113 | 105,250 | 0.9702× | 0.97× | ✅ |
| atomic | 51,012 | 51,703 | 0.9866× | 0.98× | ✅ |
| process-mode | 15,903 | 17,842 | 0.8913× | 0.89× | ✅ |
| http2-concurrent | 359,805 | 422,107 | 0.8524× | 0.85× | ✅ |
| websocket-64k | 84,927 | 160,007 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,336 | 17,416 | 0.6509× | 0.65× | ✅ |
| upload | 417,437 | 1,260,675 | 0.3311× | 0.34× | ✅ |
| static | 33,366 | 64,872 | 0.5143× | 0.52× | ✅ |
| client | 18,913 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,118 | 21,785 | 0.9235× | 0.93× | ✅ |
| pgsql | 23,182 | 25,409 | 0.9124× | 0.92× | ✅ |
| sqlite | 23,747 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,235 | 88,043 | 0.9567× | 0.96× | ✅ |
| dns | 231,671 | 234,924 | 0.9862× | 0.99× | ✅ |
| file | 104,161 | 134,359 | 0.7752× | 0.79× | ✅ |

Geometric mean 0.8365×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
