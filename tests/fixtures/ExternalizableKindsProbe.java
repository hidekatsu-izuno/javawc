import java.io.*;

public class ExternalizableKindsProbe {
    interface UnusedHooks extends Externalizable {
        default void writeExternal(ObjectOutput out) { throw new AssertionError("writeExternal"); }
        default void readExternal(ObjectInput in) { throw new AssertionError("readExternal"); }
    }

    public record Data(int number) implements UnusedHooks {}
    public enum Tag implements UnusedHooks { ONE }

    public static void main(String[] args) throws Exception {
        if ("write".equals(args[0])) {
            try (ObjectOutputStream out = new ObjectOutputStream(System.out)) {
                out.useProtocolVersion(Integer.parseInt(args[1]));
                out.writeObject(new Data(42));
                out.writeObject(Tag.ONE);
            }
        } else {
            try (ObjectInputStream in = new ObjectInputStream(System.in)) {
                System.out.println(((Data) in.readObject()).number());
                System.out.println(in.readObject() == Tag.ONE);
            }
        }
    }
}
