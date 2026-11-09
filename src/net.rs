//! Interface counters from `/proc/net/dev` and the default route's interface
//! from `/proc/net/route` and `/proc/net/ipv6_route`.

use std::fs;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Counters {
    pub rx_bytes: u64,
    pub rx_packets: u64,
    pub tx_bytes: u64,
    pub tx_packets: u64,
}

/// The counters of interface `name`.
pub fn counters(name: &str) -> Option<Counters> {
    parse_dev(&fs::read_to_string("/proc/net/dev").ok()?, name)
}

fn parse_dev(text: &str, name: &str) -> Option<Counters> {
    // Two header lines, then "name: rx_bytes rx_packets ... (8 rx fields)
    // tx_bytes tx_packets ...". There may be no space after the colon.
    text.lines().skip(2).find_map(|line| {
        let (iface, stats) = line.split_once(':')?;
        if iface.trim() != name {
            return None;
        }
        let f: Vec<u64> = stats
            .split_whitespace()
            .map(|v| v.parse().unwrap_or(0))
            .collect();
        (f.len() >= 10).then(|| Counters {
            rx_bytes: f[0],
            rx_packets: f[1],
            tx_bytes: f[8],
            tx_packets: f[9],
        })
    })
}

/// The interface of the default route (IPv4 preferred, lowest metric first).
pub fn default_interface() -> Option<String> {
    let v4 = fs::read_to_string("/proc/net/route").unwrap_or_default();
    let v6 = fs::read_to_string("/proc/net/ipv6_route").unwrap_or_default();
    default_v4(&v4).or_else(|| default_v6(&v6))
}

const RTF_UP: u32 = 0x1;

fn default_v4(text: &str) -> Option<String> {
    // Iface Destination Gateway Flags RefCnt Use Metric Mask ...
    text.lines()
        .skip(1)
        .filter_map(|line| {
            let f: Vec<&str> = line.split_whitespace().collect();
            let flags = u32::from_str_radix(f.get(3)?, 16).ok()?;
            let metric: u32 = f.get(6)?.parse().ok()?;
            (f[1] == "00000000" && f.get(7) == Some(&"00000000") && flags & RTF_UP != 0)
                .then(|| (metric, f[0].to_owned()))
        })
        .min()
        .map(|(_, iface)| iface)
}

fn default_v6(text: &str) -> Option<String> {
    // dest dest_len src src_len next_hop metric refcnt use flags iface
    text.lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split_whitespace().collect();
            let iface = *f.get(9)?;
            let metric = u32::from_str_radix(f[5], 16).ok()?;
            let flags = u32::from_str_radix(f[8], 16).ok()?;
            let default = f[0].bytes().all(|b| b == b'0') && f[1] == "00";
            (default && flags & RTF_UP != 0 && iface != "lo").then(|| (metric, iface.to_owned()))
        })
        .min()
        .map(|(_, iface)| iface)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dev() {
        let text = "\
Inter-|   Receive                                                |  Transmit
 face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed
    lo:  104446    1046    0    0    0     0          0         0   104446    1046    0    0    0     0       0          0
wlp3s0:1355752573 2051947    0 158641    0     0          0         0 440881246  710927    0   69    0     0       0          0
";
        assert_eq!(
            parse_dev(text, "wlp3s0"),
            Some(Counters {
                rx_bytes: 1355752573,
                rx_packets: 2051947,
                tx_bytes: 440881246,
                tx_packets: 710927,
            })
        );
        assert_eq!(parse_dev(text, "lo").unwrap().tx_packets, 1046);
        assert_eq!(parse_dev(text, "eth0"), None);
        assert_eq!(parse_dev(text, "face |bytes"), None);
    }

    #[test]
    fn finds_default_routes() {
        let v4 = "\
Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT
wlp3s0\t00000000\t01B2A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0
eth0\t00000000\t0101A8C0\t0003\t0\t0\t100\t00000000\t0\t0\t0
eth1\t00000000\t0101A8C0\t0002\t0\t0\t0\t00000000\t0\t0\t0
wlp3s0\t00B2A8C0\t00000000\t0001\t0\t0\t600\t00FFFFFF\t0\t0\t0
";
        assert_eq!(default_v4(v4).as_deref(), Some("eth0"));
        assert_eq!(
            default_v4(&v4.replace("eth0\t0000", "eth0\t0100")).as_deref(),
            Some("wlp3s0")
        );
        assert_eq!(default_v4(""), None);

        let z = "00000000000000000000000000000000";
        let v6 = format!(
            "2a02810a088aed000000000000000000 40 {z} 00 {z} 00000258 0000000d 00000000 00000001   wlp3s0\n\
             {z} 00 {z} 00 fe80000000000000e2286dfffe4bbfef 00000400 00000001 00000000 00000003   wwan0\n\
             {z} 00 {z} 00 {z} ffffffff 00000001 00000000 00200200       lo\n"
        );
        assert_eq!(default_v6(&v6).as_deref(), Some("wwan0"));
    }
}
