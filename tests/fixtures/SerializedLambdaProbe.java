import java.io.*;
import java.util.Base64;
import java.util.function.*;

public class SerializedLambdaProbe {
    interface Operation extends Serializable, IntUnaryOperator {}
    interface Text extends Serializable, Function<String, String> {}

    static Operation offset(int n, long delta) {
        return value -> value + n + (int) delta;
    }

    static Operation mixed(boolean positive, byte small, short medium, char letter, float f, double d) {
        return value -> (positive ? value : -value) + small + medium + letter + (int) f + (int) d;
    }

    static Text prefix(String prefix) {
        return prefix::concat;
    }

    static void write() throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        ObjectOutputStream out = new ObjectOutputStream(bytes);
        Operation add = offset(2, 9L);
        out.writeObject(add);
        out.writeObject(add);
        out.writeObject(prefix("prefix-"));
        out.writeObject((Text) String::trim);
        out.writeObject(mixed(false, (byte) -12, (short) -321, 'あ', 1.5f, -3.75));
        out.close();
        System.out.println(Base64.getEncoder().encodeToString(bytes.toByteArray()));
    }

    public static void main(String[] args) throws Exception {
        if (args.length == 0) {
            write();
            return;
        }
        byte[] bytes = Base64.getDecoder().decode(args[0]);
        ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes));
        Operation add = (Operation) in.readObject();
        System.out.println(add.applyAsInt(3));
        System.out.println(add == in.readObject());
        System.out.println(((Text) in.readObject()).apply("value"));
        System.out.println(((Text) in.readObject()).apply("  trimmed  "));
        System.out.println(((Operation) in.readObject()).applyAsInt(8));
        in.close();
    }
}
