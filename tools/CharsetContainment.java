import java.nio.charset.*;
import java.util.*;

// Run on each reference JDK. Built-in providers distinguish their own
// implementation classes from application charsets with the same names.
public class CharsetContainment {
    static class Custom extends Charset {
        Custom(String name) { super(name, null); }
        public boolean contains(Charset other) { return this == other; }
        public CharsetEncoder newEncoder() { throw new UnsupportedOperationException(); }
        public CharsetDecoder newDecoder() { throw new UnsupportedOperationException(); }
    }

    public static void main(String[] args) {
        Collection<Charset> standard = Charset.availableCharsets().values();
        Map<String, Charset> custom = new TreeMap<>();
        for (Charset cs : standard) {
            custom.put(cs.name(), new Custom(cs.name()));
            for (String alias : cs.aliases()) custom.put(alias, new Custom(alias));
        }
        for (Charset owner : standard) {
            String nil;
            try {
                nil = String.valueOf(owner.contains(null));
            } catch (NullPointerException e) {
                nil = "throws";
            }
            Set<String> builtins = new TreeSet<>(), names = new TreeSet<>();
            for (Charset candidate : standard)
                if (owner.contains(candidate)) builtins.add(candidate.name());
            for (Charset candidate : custom.values())
                if (owner.contains(candidate)) names.add(candidate.name());
            System.out.println(owner.name() + "\t" + nil + "\t" + String.join(",", builtins)
                    + "\t" + (names.isEmpty() ? "-" : String.join(",", names)));
        }
    }
}
