import java.io.IOException;
import java.io.InvalidObjectException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.util.Map;

public final class SerializedImmutableMapsProbe {
    private static final class Replacing extends ObjectOutputStream {
        Replacing() throws IOException {
            super(System.out);
            enableReplaceObject(true);
        }
        protected Object replaceObject(Object value) {
            if ("replace-key".equals(value)) return "duplicate";
            if ("replace-value".equals(value)) return null;
            return value;
        }
    }

    @SuppressWarnings("unchecked")
    public static void main(String[] args) throws Exception {
        if (args[0].equals("emit")) {
            String shared = new String("shared");
            Map<String, String> one = Map.of("key", shared);
            Map<String, String> many = Map.ofEntries(Map.entry("Aa", shared),
                    Map.entry("BB", "collision"), Map.entry("third", shared));
            ObjectOutputStream out = new Replacing();
            out.writeObject(new Object[] {Map.of(), one, many, Map.copyOf(many), shared});
            out.writeObject(Map.of("replace-key", "a", "duplicate", "b"));
            out.writeObject(Map.of("key", "replace-value"));
            out.flush();
            return;
        }
        ObjectInputStream input = new ObjectInputStream(System.in);
        Object[] data = (Object[]) input.readObject();
        Map<String, String> one = (Map<String, String>) data[1];
        Map<String, String> many = (Map<String, String>) data[2];
        System.out.println((data[0] == Map.of()) + "/" + (one.get("key") == data[4])
                + "/" + (many == data[3]) + "/" + (many.get("Aa") == data[4])
                + "/" + many.get("BB") + "/" + (many.get("third") == data[4]));
        try {
            many.put("key", "value");
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
        for (int i = 0; i < 2; i++) {
            try {
                input.readObject();
                throw new AssertionError();
            } catch (InvalidObjectException expected) {
                System.out.println(expected.getMessage() + "/" + expected.getCause().getClass().getName());
            }
        }
    }
}
