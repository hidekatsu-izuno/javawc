import java.nio.*;
import java.util.Arrays;
import javax.crypto.*;
import java.security.Key;

public class NullCipherProbe {
    public static void main(String[] args) throws Exception {
        Cipher c = new NullCipher();
        System.out.println(c.getAlgorithm());
        System.out.println(c.getBlockSize() + ":" + c.getOutputSize(17));
        System.out.println(c.getIV().length + ":" + (c.getParameters() == null));
        byte[] input = {0, 7, 8, 9};
        byte[] copy = c.update(input);
        System.out.println(copy != input && Arrays.equals(copy, input));
        System.out.println(Arrays.toString(c.doFinal(input, 1, 2)));
        System.out.println(c.doFinal() == null);
        System.out.println(c.update(new byte[0]) == null);
        c.init(Cipher.ENCRYPT_MODE, (Key)null);
        System.out.println(c.doFinal(input, 0, 3, input, 1));
        System.out.println(Arrays.toString(input));
        ByteBuffer source = ByteBuffer.wrap(input, 1, 2);
        ByteBuffer out = ByteBuffer.allocateDirect(5);
        out.position(2);
        System.out.println(c.doFinal(source,out));
        System.out.println(source.position() + ":" + out.position() + ":" + out.get(3));
        try { c.updateAAD(new byte[1]); }
        catch (UnsupportedOperationException expected) { System.out.println("no AAD"); }
        try { Cipher.getInstance("NullCipher"); }
        catch (java.security.NoSuchAlgorithmException expected) { System.out.println("explicit only"); }
        Throwable cause = new IllegalArgumentException();
        System.out.println(new DecapsulateException("no key", cause).getCause()==cause);
    }
}
