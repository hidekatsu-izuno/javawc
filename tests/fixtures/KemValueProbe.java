import javax.crypto.*;
import javax.crypto.spec.SecretKeySpec;
import java.util.Arrays;

public class KemValueProbe {
    public static void main(String[] args) {
        byte[] enc = {1,2}, params = {3};
        SecretKey key = new SecretKeySpec(enc, "Generic");
        KEM.Encapsulated result = new KEM.Encapsulated(key, enc, params);
        enc[0] = 0;
        params[0] = 0;
        result.encapsulation()[0] = 9;
        result.params()[0] = 9;
        System.out.println(result.key() == key);
        System.out.println(Arrays.toString(result.encapsulation()));
        System.out.println(Arrays.toString(result.params()));
        System.out.println(new KEM.Encapsulated(key, enc, null).params() == null);
        try { new KEM.Encapsulated(key, null, null); }
        catch (NullPointerException expected) { System.out.println("null rejected"); }
    }
}
