import java.nio.charset.*;
import java.util.Locale;

public class CharsetContainmentProbe {
    static class Custom extends Charset {
        Custom(String name) { super(name, null); }
        public CharsetEncoder newEncoder() { throw new UnsupportedOperationException(); }
        public CharsetDecoder newDecoder() { throw new UnsupportedOperationException(); }
        public boolean contains(Charset cs) { return this == cs; }
    }

    public static void main(String[] args) throws Exception {
        Charset[] all = Charset.availableCharsets().values().toArray(new Charset[0]);
        Charset[] custom = {new Custom("US-ASCII"), new Custom("UTF-8"), new Custom("GBK"),
                new Custom("x-test"), new Custom("X-Private"), new Custom("Xtest")};
        for (Charset owner : all) {
            // The Java 8 Linux reference also ships this X11-only codec,
            // which is absent from the runtime registry.
            if (owner.name().equals("x-COMPOUND_TEXT")) continue;
            owner.aliases();
            StringBuilder row = new StringBuilder(owner.displayName(Locale.JAPAN));
            row.append(" ").append(owner.isRegistered()).append(" ");
            try {
                row.append(owner.contains(null));
            } catch (NullPointerException expected) {
                row.append("null");
            }
            row.append(" ");
            for (Charset other : all) {
                if (!other.name().equals("x-COMPOUND_TEXT")) row.append(owner.contains(other) ? '1' : '0');
            }
            row.append(" ");
            for (Charset other : custom) row.append(owner.contains(other) ? '1' : '0');
            System.out.println(row);
        }
        for (Charset cs : custom) {
            System.out.println(cs.displayName(null) + " " + cs.isRegistered() + " "
                    + cs.contains(cs) + " " + cs.contains(StandardCharsets.UTF_8));
        }
        System.out.println(CharsetDecoder.class.getDeclaredConstructor(
                Charset.class, float.class, float.class).getModifiers());
        System.out.println(CharsetEncoder.class.getDeclaredConstructor(
                Charset.class, float.class, float.class).getModifiers());
        System.out.println(CharsetEncoder.class.getDeclaredConstructor(
                Charset.class, float.class, float.class, byte[].class).getModifiers());
        Exception cause = new Exception("failure");
        CoderMalfunctionError error = CoderMalfunctionError.class.getConstructor(Exception.class)
                .newInstance(cause);
        System.out.println(error.getMessage() + " " + (error.getCause() == cause));
    }
}
