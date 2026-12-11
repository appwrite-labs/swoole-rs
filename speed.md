# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `efda786` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,943 | 15,790 | 0.8830× | 0.89× | ✅ |
| echo-1k | 17,039 | 18,740 | 0.9092× | 0.91× | ✅ |
| json | 22,195 | 23,648 | 0.9386× | 0.95× | ✅ |
| service-health | 16,563 | 18,411 | 0.8996× | 0.91× | ✅ |
| websocket | 7,006 | 8,525 | 0.8219× | 0.82× | ✅ |
| timer | 206,272 | 274,646 | 0.7510× | 0.75185× | ✅ |
| app | 129,988 | 139,742 | 0.9302× | 0.92× | ✅ |
| http2 | 19,243 | 21,500 | 0.8950× | 0.92× | ✅ |
| table | 222,508 | 245,973 | 0.9046× | 0.91× | ✅ |
| channel | 92,146 | 101,791 | 0.9052× | 0.9× | ✅ |
| task | 32,992 | 33,347 | 0.9894× | 0.98× | ✅ |
| mysql | 50,816 | 51,654 | 0.9838× | 0.97× | ✅ |
| http-client | 35,646 | 37,489 | 0.9508× | 0.9355× | ✅ |
| gzip | 194,699 | 197,622 | 0.9852× | 0.99× | ✅ |
| websocket-deflate | 180,058 | 181,546 | 0.9918× | 0.99× | ✅ |
| tcp-length | 4,806 | 5,006 | 0.9602× | 0.96× | ✅ |
| tcp-eof | 5,173 | 10,436 | 0.4957× | 0.5× | ✅ |
| udp | 7,731 | 8,202 | 0.9426× | 0.95× | ✅ |
| connect | 18,607 | 20,438 | 0.9104× | 0.89714× | ✅ |
| https | 106,805 | 109,111 | 0.9789× | 0.98× | ✅ |
| wss | 102,124 | 105,098 | 0.9717× | 0.97× | ✅ |
| atomic | 51,069 | 51,737 | 0.9871× | 0.98× | ✅ |
| process-mode | 16,003 | 16,841 | 0.9502× | 0.94295× | ✅ |
| http2-concurrent | 363,565 | 427,392 | 0.8507× | 0.85× | ✅ |
| websocket-64k | 84,961 | 160,010 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,009 | 16,823 | 0.6544× | 0.67314× | ✅ |
| upload | 417,488 | 1,260,432 | 0.3312× | 0.34× | ✅ |
| static | 33,279 | 64,422 | 0.5166× | 0.52× | ✅ |
| client | 18,990 | 20,228 | 0.9388× | 0.93× | ✅ |
| socket | 20,195 | 21,536 | 0.9378× | 0.93× | ✅ |
| pgsql | 23,352 | 26,641 | 0.8765× | 0.92× | ✅ |
| sqlite | 23,752 | 25,848 | 0.9189× | 0.92× | ✅ |
| curl | 84,267 | 87,591 | 0.9621× | 0.96× | ✅ |
| dns | 231,141 | 233,858 | 0.9884× | 0.99× | ✅ |
| file | 103,488 | 129,430 | 0.7996× | 0.79× | ✅ |

Geometric mean 0.8433×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
