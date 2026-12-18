import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import org.ietf.jgss.*;

public class JgssTokenProbe {
    private static void check(byte[] token, boolean stream) throws Exception {
        GSSContext context = GSSManager.getInstance().createContext((GSSCredential) null);
        try {
            if (stream) {
                context.acceptSecContext(new ByteArrayInputStream(token), new ByteArrayOutputStream());
            } else {
                byte[] framed = new byte[token.length + 2];
                System.arraycopy(token, 0, framed, 1, token.length);
                context.acceptSecContext(framed, 1, token.length);
            }
            throw new AssertionError();
        } catch (GSSException expected) {
            System.out.println(expected.getMajor() + " " + expected.getMinor() + " " + expected.getMinorString()
                + " " + context.getMech() + " " + context.isEstablished());
        } finally {
            context.dispose();
        }
    }
    public static void main(String[] args) throws Exception {
        for (byte[] token : new byte[][] {
            {}, {0x61}, {0x60}, {0x60, (byte) 0x85}, {0x60, 3, 6, 1},
            {0x60, 3, 4, 1, 42}, {0x60, 3, 6, 1, 42}, {0x60, (byte)0x81, 3, 6, 1, 42}
        }) {
            check(token, false);
            check(token, true);
        }
    }
}
