import java.net.InetAddress;
import java.net.UnknownHostException;
import java.net.spi.InetAddressResolver;
import java.net.spi.InetAddressResolver.LookupPolicy;
import java.net.spi.InetAddressResolverProvider;
import java.util.stream.Stream;

public class NetResolverProbe {
    private static int installs;
    private static int lookups;
    private static InetAddressResolver fallback;

    public static class Provider extends InetAddressResolverProvider {
        public String name() { return "probe"; }
        public InetAddressResolver get(Configuration config) {
            installs++;
            fallback = config.builtinResolver();
            System.out.println(fallback == config.builtinResolver());
            System.out.println(!config.lookupLocalHostName().isEmpty());
            return new Resolver();
        }
    }

    private static final class Resolver implements InetAddressResolver {
        public Stream<InetAddress> lookupByName(String host, LookupPolicy policy) throws UnknownHostException {
            lookups++;
            if (host.equals("empty.invalid")) return Stream.empty();
            if (host.equals("missing.invalid")) throw new UnknownHostException(host);
            if (!host.equals("sample.invalid") && !host.equals("reverse.invalid"))
                return fallback.lookupByName(host, policy);
            if (host.equals("sample.invalid")) {
                // IPv6 availability depends on the host and process sandbox.
                System.out.println("IPv4=" + ((policy.characteristics() & LookupPolicy.IPV4) != 0));
            }
            return Stream.of(InetAddress.getByAddress(host, new byte[]{(byte)192, 0, 2, 11}),
                             InetAddress.getByAddress(host, new byte[]{(byte)192, 0, 2, 12}));
        }
        public String lookupByAddress(byte[] addr) throws UnknownHostException {
            if (addr[3] == 11) return "reverse.invalid";
            throw new UnknownHostException();
        }
    }

    public static void main(String[] args) throws Exception {
        for (int i = 0; i < 32; i++) {
            try {
                System.out.println(LookupPolicy.of(i).characteristics());
            } catch (IllegalArgumentException expected) {
                System.out.println(expected.getMessage());
            }
        }
        System.out.println(InetAddress.getByName("127.0.0.1").getHostAddress());
        System.out.println("numeric=" + lookups);
        InetAddress[] addresses = InetAddress.getAllByName("sample.invalid");
        System.out.println(addresses.getClass().getName());
        for (InetAddress address : addresses) System.out.println(address);
        System.out.println(addresses[0].getCanonicalHostName());
        System.out.println(addresses[1].getCanonicalHostName());
        System.out.println(InetAddress.getByName("reverse.invalid").getHostAddress());
        for (String name : new String[]{"missing.invalid", "empty.invalid"}) {
            try {
                System.out.println(InetAddress.getByName(name));
            } catch (UnknownHostException expected) {
                System.out.println("unknown " + name);
            }
        }
        System.out.println("installs=" + installs);
        System.out.println(fallback.lookupByName("localhost", LookupPolicy.of(LookupPolicy.IPV4))
                .findFirst().get().isLoopbackAddress());
    }
}
