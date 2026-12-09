# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `a254961` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,031 | 15,796 | 0.8883× | 0.89× | ✅ |
| echo-1k | 17,083 | 18,757 | 0.9107× | 0.91× | ✅ |
| json | 22,276 | 23,633 | 0.9426× | 0.95× | ✅ |
| service-health | 16,633 | 18,355 | 0.9062× | 0.91× | ✅ |
| websocket | 7,017 | 8,505 | 0.8251× | 0.82× | ✅ |
| timer | 206,020 | 327,496 | 0.6291× | 0.63× | ✅ |
| app | 130,421 | 141,590 | 0.9211× | 0.92× | ✅ |
| http2 | 19,943 | 21,351 | 0.9340× | 0.92× | ✅ |
| table | 222,581 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,222 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,085 | 33,520 | 0.9870× | 0.98× | ✅ |
| mysql | 50,852 | 52,291 | 0.9725× | 0.97× | ✅ |
| http-client | 35,590 | 37,709 | 0.9438× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,746 | 8,137 | 0.9519× | 0.95× | ✅ |
| connect | 18,594 | 20,593 | 0.9029× | 0.89× | ✅ |
| https | 106,896 | 109,373 | 0.9774× | 0.98× | ✅ |
| wss | 102,129 | 105,253 | 0.9703× | 0.97× | ✅ |
| atomic | 51,143 | 51,703 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,051 | 17,839 | 0.8998× | 0.89× | ✅ |
| http2-concurrent | 361,047 | 422,109 | 0.8553× | 0.85× | ✅ |
| websocket-64k | 84,957 | 160,007 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,416 | 0.6551× | 0.65× | ✅ |
| upload | 417,577 | 1,260,675 | 0.3312× | 0.34× | ✅ |
| static | 33,335 | 64,825 | 0.5142× | 0.52× | ✅ |
| client | 19,036 | 20,468 | 0.9301× | 0.93× | ✅ |
| socket | 20,251 | 21,786 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,284 | 25,376 | 0.9176× | 0.92× | ✅ |
| sqlite | 23,886 | 25,876 | 0.9231× | 0.92× | ✅ |
| curl | 84,403 | 87,853 | 0.9607× | 0.96× | ✅ |
| dns | 231,503 | 234,516 | 0.9872× | 0.99× | ✅ |
| file | 110,142 | 139,669 | 0.7886× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
