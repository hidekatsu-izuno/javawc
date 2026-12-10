import java.security.NoSuchAlgorithmException;
import java.security.Provider;

public final class SecurityProviderInstanceProbe {
    private static final class Example extends Provider {
        Example() { super("Probe", 1, "provider"); }
        void add(Service service) { putService(service); }
        void remove(Service service) { removeService(service); }
    }

    public static final class Both {
        private final String value;
        public Both() { value = "default"; }
        public Both(String value) { this.value = value; }
        @Override public String toString() { return value; }
    }

    public static final class Generic {
        public Generic(CharSequence value) { }
        @Override public String toString() { return "sequence"; }
    }

    public static final class Parameter {
        private final Object value;
        public Parameter(Object value) { this.value = value; }
        @Override public String toString() { return "configured:" + value; }
    }

    private static final class Hidden {
        public Hidden() { }
    }

    public static final class Throwing {
        public Throwing() { throw new IllegalArgumentException("constructor failure"); }
    }

    public static void main(String[] args) {
        Example provider = new Example();
        Provider.Service custom = service(provider, "Custom", "one", Both.class.getName());
        construct(custom, null);
        provider.add(custom);
        construct(custom, null);
        construct(custom, "passed value");
        provider.remove(custom);
        construct(custom, null);
        Provider.Service generic = service(provider, "Custom", "two", Generic.class.getName());
        provider.add(generic);
        construct(generic, "string");
        construct(generic, null);
        Provider.Service digest = service(provider, "MessageDigest", "three", Both.class.getName());
        provider.add(digest);
        construct(digest, null);
        construct(digest, "unused");
        Provider.Service terminal = service(provider, "TerminalFactory", "four", Parameter.class.getName());
        provider.add(terminal);
        construct(terminal, "parameters");
        construct(terminal, null);
        for (String name : new String[]{Hidden.class.getName(), Throwing.class.getName(), "unavailable.Implementation"}) {
            Provider.Service test = service(provider, "Custom", "five", name);
            provider.add(test);
            construct(test, null);
        }
        try {
            Both.class.getDeclaredMethod("missing", int.class, null, String[].class);
        } catch (NoSuchMethodException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            Both.class.getConstructor((Class<?>[]) null).getName();
            Both.class.getConstructor(String[].class, int.class);
        } catch (NoSuchMethodException expected) {
            System.out.println(expected.getMessage());
        }
    }

    private static Provider.Service service(Provider provider, String type, String algorithm, String implementation) {
        return new Provider.Service(provider, type, algorithm, implementation, null, null);
    }

    private static void construct(Provider.Service service, Object args) {
        try {
            System.out.println(service.newInstance(args));
        } catch (NoSuchAlgorithmException expected) {
            System.out.print(expected.getMessage());
            Throwable cause = expected.getCause();
            if (cause != null) {
                System.out.print(":" + cause.getClass().getSimpleName() + ":" + cause.getMessage());
            }
            System.out.println();
        }
    }
}
