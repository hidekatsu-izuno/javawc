package builtinfield;

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.InputStream;
import java.io.PrintStream;
import java.io.StreamTokenizer;
import java.io.StringReader;
import java.lang.reflect.Field;
import java.math.BigDecimal;
import java.util.concurrent.atomic.AtomicInteger;

public final class BuiltinFieldTransferProbe {
    public interface Access {
        Object read(Field field, Object receiver) throws Exception;
        void write(Field field, Object receiver, Object value) throws Exception;
        long writeByte(Field field, Object receiver, byte value) throws Exception;
        double writeFloat(Field field, Object receiver, float value) throws Exception;
        boolean check(Field field, Object receiver);
        boolean override(Field field);
        String failure(Field field, Object receiver, Object value);
        Field zeroField() throws Exception;
        BigDecimal zero();
        void writeStreamByte(int value) throws Exception;
    }

    private static final class Loader extends ClassLoader {
        Access loadBody() throws Exception {
            try (InputStream stream = BuiltinFieldTransferProbe.class.getResourceAsStream("/builtin-field-body.bin")) {
                byte[] bytes = stream.readAllBytes();
                return (Access) defineClass(null, bytes, 0, bytes.length).getConstructor().newInstance();
            }
        }
    }

    public static void main(String[] args) throws Exception {
        Access remote = new Loader().loadBody();
        StreamTokenizer tokenizer = new StreamTokenizer(new StringReader(""));
        Field token = StreamTokenizer.class.getField("ttype");
        Field number = StreamTokenizer.class.getField("nval");
        Field text = StreamTokenizer.class.getField("sval");
        tokenizer.ttype = 81;
        System.out.println("primitive " + remote.read(token, tokenizer) + "/"
                + remote.writeByte(token, tokenizer, (byte) 43) + "/" + tokenizer.ttype + "/"
                + remote.writeFloat(number, tokenizer, -3.5f) + "/" + tokenizer.nval);
        String value = new String("token");
        Object before = remote.read(text, tokenizer);
        remote.write(text, tokenizer, value);
        System.out.println("reference " + (before == null) + "/" + (tokenizer.sval == value)
                + "/" + (remote.read(text, tokenizer) == value));
        System.out.println("invalid " + remote.failure(token, null, 1) + "/"
                + remote.failure(token, new Object(), 1)
                + "/" + remote.failure(token, tokenizer, 1.0)
                + "/" + remote.failure(text, tokenizer, new Object()));

        Field primitive = Integer.class.getField("TYPE");
        Field maximum = Long.class.getField("MAX_VALUE");
        Field zero = BigDecimal.class.getField("ZERO");
        Field returned = remote.zeroField();
        System.out.println("static " + (remote.read(primitive, new Object()) == int.class)
                + "/" + remote.read(maximum, null)
                + "/" + (remote.read(zero, null) == BigDecimal.ZERO)
                + "/" + (returned.get(null) == remote.zero())
                + "/" + remote.failure(primitive, null, void.class));

        Field out = System.class.getField("out");
        PrintStream initial = System.out;
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        PrintStream replacement = new PrintStream(bytes);
        boolean same = remote.read(out, null) == initial;
        boolean replaced;
        try {
            System.setOut(replacement);
            replaced = remote.read(out, null) == replacement;
        } finally {
            System.setOut(initial);
        }
        System.out.println("stream " + same + "/" + replaced + "/" + (remote.read(out, null) == initial));

        Field written = DataOutputStream.class.getDeclaredField("written");
        DataOutputStream other = new DataOutputStream(new ByteArrayOutputStream());
        boolean protectedReceiver = remote.check(written, remote);
        long updated = remote.writeByte(written, remote, (byte) 12);
        remote.writeStreamByte(3);
        System.out.println("protected " + protectedReceiver + "/" + remote.check(written, other)
                + "/" + remote.failure(written, other, 1) + "/" + updated + "/" + remote.read(written, remote));

        Field privateValue = AtomicInteger.class.getDeclaredField("value");
        AtomicInteger counter = new AtomicInteger(5);
        boolean accessible = remote.override(privateValue);
        if (accessible) {
            remote.write(privateValue, counter, (short) 19);
            System.out.println("opened " + privateValue.canAccess(counter) + "/" + counter.get());
        } else {
            System.out.println("closed " + privateValue.canAccess(counter) + "/"
                    + remote.failure(privateValue, counter, 19) + "/" + counter.get());
        }
    }
}
