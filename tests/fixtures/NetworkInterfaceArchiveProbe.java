import java.lang.reflect.Method;
import java.net.Inet6Address;
import java.net.InetAddress;
import java.net.InterfaceAddress;
import java.net.NetworkInterface;
import java.util.Arrays;
import java.util.Collections;
import java.util.Enumeration;
import java.util.List;
import java.util.stream.Stream;

public final class NetworkInterfaceArchiveProbe {
    public static void main(String[] args) throws Exception {
        List<NetworkInterface> interfaces = Collections.list(NetworkInterface.getNetworkInterfaces());
        System.out.println("count=" + interfaces.size());
        for (NetworkInterface network : interfaces) {
            inspect(network);
        }
        for (int index : new int[] {-1, 0, Integer.MAX_VALUE}) {
            try {
                System.out.println("index=" + index + "|" + NetworkInterface.getByIndex(index));
            } catch (IllegalArgumentException e) {
                System.out.println("index=" + index + "|" + e.getMessage());
            }
        }
        System.out.println("absent=" + NetworkInterface.getByName("javawc-nonexistent-interface"));
        try {
            NetworkInterface.getByName(null);
        } catch (NullPointerException e) {
            System.out.println("null name=" + e.getMessage());
        }
        try {
            NetworkInterface.getByInetAddress(null);
        } catch (NullPointerException e) {
            System.out.println("null address=" + e.getMessage());
        }

        Method enumeration = NetworkInterface.class.getMethod("getNetworkInterfaces");
        System.out.println("signature=" + enumeration.getGenericReturnType().getTypeName()
                + "|" + enumeration.getExceptionTypes()[0].getName());
        try {
            Method all = NetworkInterface.class.getMethod("networkInterfaces");
            Method addresses = NetworkInterface.class.getMethod("inetAddresses");
            Method children = NetworkInterface.class.getMethod("subInterfaces");
            System.out.println("stream=" + ((Stream<?>) all.invoke(null)).count());
            for (NetworkInterface network : interfaces) {
                System.out.println("stream " + network.getName() + "=" + ((Stream<?>) addresses.invoke(network)).count()
                        + "|" + ((Stream<?>) children.invoke(network)).count());
            }
        } catch (NoSuchMethodException e) {
            System.out.println("stream=unavailable");
        }
    }

    private static void inspect(NetworkInterface network) throws Exception {
        String name = network.getName();
        NetworkInterface byName = NetworkInterface.getByName(name);
        NetworkInterface byIndex = NetworkInterface.getByIndex(network.getIndex());
        System.out.println("interface=" + network + "|" + network.getIndex() + "|" + network.getDisplayName()
                + "|" + network.equals(byName) + "|" + network.equals(byIndex) + "|" + network.hashCode()
                + "|" + (network.getParent() == null) + "|" + network.isVirtual()
                + "|" + Collections.list(network.getSubInterfaces()).size());
        System.out.println("properties=" + network.isUp() + "|" + network.isLoopback() + "|"
                + network.isPointToPoint() + "|" + network.supportsMulticast() + "|" + network.getMTU()
                + "|" + Arrays.toString(network.getHardwareAddress()));
        Enumeration<InetAddress> addresses = network.getInetAddresses();
        while (addresses.hasMoreElements()) {
            InetAddress address = addresses.nextElement();
            NetworkInterface owner = NetworkInterface.getByInetAddress(address);
            String scope = "";
            if (address instanceof Inet6Address) {
                Inet6Address v6 = (Inet6Address) address;
                scope = "|" + v6.getScopeId() + "|" + (v6.getScopedInterface() == network);
            }
            System.out.println("address=" + address.getHostAddress() + "|" + address.getClass().getSimpleName()
                    + "|" + owner.getName() + scope);
        }
        List<InterfaceAddress> bindings = network.getInterfaceAddresses();
        List<InterfaceAddress> fresh = byName.getInterfaceAddresses();
        for (int i = 0; i < bindings.size(); i++) {
            InterfaceAddress binding = bindings.get(i);
            System.out.println("binding=" + binding + "|" + binding.getNetworkPrefixLength() + "|"
                    + binding.hashCode() + "|" + binding.equals(fresh.get(i)));
        }
        int count = bindings.size();
        boolean immutable = false;
        try {
            bindings.clear();
        } catch (UnsupportedOperationException e) {
            immutable = true;
        }
        System.out.println("binding snapshot=" + (network.getInterfaceAddresses().size() == count) + "|" + immutable);
    }
}
