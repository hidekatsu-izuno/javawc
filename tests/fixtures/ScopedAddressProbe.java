import java.net.*;

public class ScopedAddressProbe {
    public static void main(String[] args) throws Exception {
        byte[] data = new byte[16];
        data[15] = 1;
        for (int scope : new int[]{-1, 0, 1, 17}) {
            Inet6Address a = Inet6Address.getByAddress("[alias]", data, scope);
            data[15] = 2;
            System.out.println(a + "/" + a.getScopeId() + "/" + (a.getScopedInterface() == null));
            data[15] = 1;
        }
        Inet6Address a = Inet6Address.getByAddress(null, data, (NetworkInterface) null);
        System.out.println(a + "/" + a.getScopeId());
        NetworkInterface loop = NetworkInterface.getByName("lo");
        Inet6Address scoped = Inet6Address.getByAddress(null, data, loop);
        System.out.println(scoped + "/" + (scoped.getScopedInterface() == loop)
                + "/" + (scoped.getScopeId() == loop.getIndex()) + "/" + a.equals(scoped));
        data[0] = (byte) 0xfe; data[1] = (byte) 0x80;
        try { Inet6Address.getByAddress(null, data, loop); }
        catch (UnknownHostException e) { System.out.println(e.getMessage()); }
        data[0] = data[1] = 0;
        data[10] = data[11] = (byte) 255;
        System.out.println(Inet6Address.getByAddress(null, data, -1));
        for (byte[] invalid : new byte[][]{null, new byte[4], new byte[17]}) {
            try { Inet6Address.getByAddress("name", invalid, 0); }
            catch (UnknownHostException e) { System.out.println(e.getMessage()); }
        }
    }
}
