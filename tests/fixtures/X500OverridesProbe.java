import java.io.ByteArrayInputStream;
import java.util.Arrays;
import java.util.HashMap;
import java.util.Map;
import javax.security.auth.x500.X500Principal;

public class X500OverridesProbe {
    public static void main(String[] args) {
        Map<String,String> input = new HashMap<>();
        input.put("CUSTOM", "1.2.3.4");
        input.put("PERSON", "2.5.4.3");
        Map<String,String> output = new HashMap<>();
        output.put("1.2.3.4", "Label");
        output.put("2.5.4.3", "Person");
        X500Principal p = new X500Principal("custom=alpha,person=Alice,O=Example", input);
        System.out.println(p.getName());
        System.out.println(p.getName("RFC2253", output));
        System.out.println(p.getName("rfc1779", output));
        System.out.println(p.getName("RFC2253", new HashMap<>()).equals(p.getName()));
        try {
            p.getName("canonical", output);
        } catch (IllegalArgumentException expected) {
            System.out.println("canonical map rejected");
        }
        output.put("2.5.4.3", "Not-Valid");
        try {
            p.getName("RFC2253", output);
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid keyword");
        }
        byte[] encoded = p.getEncoded();
        byte[] withTrailer = Arrays.copyOf(encoded, encoded.length + 1);
        withTrailer[encoded.length] = 99;
        ByteArrayInputStream stream = new ByteArrayInputStream(withTrailer);
        X500Principal fromStream = new X500Principal(stream);
        System.out.println(p.equals(fromStream) + " " + stream.read());
        ByteArrayInputStream malformed = new ByteArrayInputStream(new byte[] {48, 3, 1, 2});
        try {
            new X500Principal(malformed);
        } catch (IllegalArgumentException expected) {
            System.out.println(malformed.available());
        }
        StringBuilder dn = new StringBuilder("CN=Alice");
        for (int i = 0; i < 32; i++) dn.append(",OU=Example");
        X500Principal longName = new X500Principal(dn.toString());
        System.out.println(new X500Principal(new ByteArrayInputStream(longName.getEncoded())).equals(longName));
    }
}
