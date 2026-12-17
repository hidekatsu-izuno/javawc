import java.io.IOException;
import java.util.Arrays;
import javax.naming.ConfigurationException;
import javax.naming.ldap.*;

public class JndiLdapControlsProbe {
    public static void main(String[] args) throws Exception {
        byte[] cookie = new byte[] {5, 8, -1};
        Control request = new PagedResultsControl(256, cookie, Control.CRITICAL);
        cookie[0] = 1;
        System.out.println(request.getID());
        System.out.println(request.isCritical());
        System.out.println(Arrays.toString(request.getEncodedValue()));
        PagedResultsResponseControl response = new PagedResultsResponseControl(
            PagedResultsResponseControl.OID, false, request.getEncodedValue());
        System.out.println(response.getResultSize());
        System.out.println(Arrays.toString(response.getCookie()));
        PagedResultsControl last = new PagedResultsControl(0, false);
        System.out.println(new PagedResultsResponseControl(last.getID(), false,
            last.getEncodedValue()).getCookie() == null);
        System.out.println(new PagedResultsControl(128, new byte[130], false).getEncodedValue().length);
        try {
            new PagedResultsResponseControl(request.getID(), false, new byte[] {48, 1, 2});
        } catch (IOException expected) { System.out.println("invalid BER"); }
        SortKey[] keys = {new SortKey("sn"), new SortKey("cn", false, "2.5.13.3")};
        System.out.println(Arrays.toString(new SortControl(keys, true).getEncodedValue()));
        System.out.println(Arrays.toString(new SortControl(new String[] {"sn", "cn"}, true).getEncodedValue()));
        System.out.println(Arrays.toString(new SortControl("uid", false).getEncodedValue()));
        SortResponseControl ok = new SortResponseControl(SortResponseControl.OID, false,
            new byte[] {48, 3, 10, 1, 0});
        System.out.println(ok.isSorted() && ok.getException() == null && ok.getAttributeID() == null);
        SortResponseControl bad = new SortResponseControl(SortResponseControl.OID, false,
            new byte[] {48, 7, 10, 1, 16, -128, 2, 99, 110});
        System.out.println(bad.getResultCode());
        System.out.println(bad.getAttributeID());
        System.out.println(bad.getException().getClass().getName());
        ExtendedRequest tls = new StartTlsRequest();
        System.out.println(tls.getID());
        System.out.println(tls.getEncodedValue() == null);
        try { tls.createExtendedResponse("wrong", null, 0, 0); }
        catch (ConfigurationException expected) { System.out.println("wrong OID"); }
    }
}
