// Package this probe and its Holder class without the Adapter class.
public final class OptionalReferenceLinkageProbe {
    public interface Adapter {
        void publish();
    }

    private static final class Holder {
        static Adapter shared;
        Adapter value;

        void update(Adapter adapter) {
            value = adapter;
        }

        Adapter choose(boolean fromField) {
            Adapter result;
            if (fromField) {
                result = value;
            } else {
                result = null;
            }
            return result;
        }

        void publish() {
            System.out.println("before optional invocation");
            value.publish();
        }
    }

    private static void report(String action, Runnable operation) {
        try {
            operation.run();
        } catch (NoClassDefFoundError missing) {
            System.out.println(action + " " + missing.getMessage());
        }
    }

    public static void main(String[] args) {
        Holder holder = new Holder();
        System.out.println("default fields " + (holder.value == null) + " " + (Holder.shared == null));
        holder.value = null;
        Holder.shared = null;
        holder.update(null);
        System.out.println("descriptor results " + (holder.choose(false) == null) + " " + (holder.choose(true) == null));
        report("invoke", holder::publish);
        Object value = null;
        System.out.println("null cast " + ((Adapter) value == null));
        System.out.println("null test " + (value instanceof Adapter));
        report("cast", () -> {
            Object other = "example";
            System.out.println((Adapter) other);
        });
        report("test", () -> {
            Object other = "example";
            System.out.println(other instanceof Adapter);
        });
        report("class literal", () -> System.out.println(Adapter.class));
        try {
            Class.forName("OptionalReferenceLinkageProbe$Adapter");
            System.out.println("class lookup found adapter");
        } catch (ClassNotFoundException missing) {
            System.out.println("class lookup " + missing.getMessage());
        }
    }
}
