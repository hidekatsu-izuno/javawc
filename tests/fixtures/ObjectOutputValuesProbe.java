import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.Serializable;
import java.util.concurrent.TimeUnit;

public class ObjectOutputValuesProbe {
    enum Signal {
        HOT { @Override int number() { return 3; } },
        COLD;

        int number() { return 7; }
    }

    static final class Member implements Serializable {
        private static final long serialVersionUID = 83L;
        private final int id;
        private Member[] owner;

        Member(int id) {
            this.id = id;
        }
    }

    private static byte[] write() throws Exception {
        String text = new String("array-Ω");
        int[] ints = {-1, 2, Integer.MAX_VALUE};
        String[][] words = {{text, null, text}, null};
        Signal[] signals = {Signal.HOT, Signal.COLD, Signal.HOT, null};
        Member member = new Member(19);
        Member[] members = {member, member, null};
        member.owner = members;
        Object[][] rows = new Object[1][];
        rows[0] = rows;
        Object[] graph = {
            new boolean[] {false, true, true},
            new byte[] {-128,-1, 0, 127},
            new short[] {-32768, -19, 32767},
            new char[] {0, 'Ω', 65535},
            ints,
            new long[] {Long.MIN_VALUE, -9000000000001L, Long.MAX_VALUE},
            new float[] {-0.0f, 1.375f, Float.intBitsToFloat(0x7fa12345)},
            new double[] {0.125, Double.NEGATIVE_INFINITY, Double.longBitsToDouble(0x7ff123456789abcdL)},
            new int[][] {ints, null, new int[0]},
            words,
            signals,
            members,
            rows,
            null,
        };
        graph[13] = graph;

        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            Object[] classes = {Member.class, Signal.class, Object.class, int.class, void.class,
                    String.class, Class.class, Integer.class, int[].class, Signal[][].class};
            for (Object type : classes) out.writeObject(type);
            out.writeObject(Signal.HOT.name());
            out.writeObject(Signal.HOT);
            out.writeObject(Signal.HOT.name());
            out.writeObject(Signal.HOT);
            out.writeObject(TimeUnit.SECONDS);
            out.writeObject(graph);
            out.writeObject(graph);
            out.writeObject(graph[4]);
            out.writeUnshared(graph[4]);
            out.reset();
            out.writeObject(graph);
            out.writeObject(Signal.class);
        }
        return bytes.toByteArray();
    }

    private static void check(byte[] bytes) throws Exception {
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes))) {
            System.out.println("classes=" + (in.readObject() == Member.class) + "/"
                    + (in.readObject() == Signal.class) + "/" + (in.readObject() == Object.class)
                    + "/" + (in.readObject() == int.class) + "/" + (in.readObject() == void.class)
                    + "/" + (in.readObject() == String.class) + "/" + (in.readObject() == Class.class)
                    + "/" + (in.readObject() == Integer.class) + "/" + (in.readObject() == int[].class)
                    + "/" + (in.readObject() == Signal[][].class));
            String firstName = (String) in.readObject();
            Signal signal = (Signal) in.readObject();
            String secondName = (String) in.readObject();
            System.out.println("enums=" + (signal == Signal.HOT) + "/" + signal.number() + "/"
                    + firstName.equals(secondName) + "/" + (firstName != secondName)
                    + "/" + (in.readObject() == signal) + "/" + (in.readObject() == TimeUnit.SECONDS));
            Object[] graph = (Object[]) in.readObject();
            char[] chars = (char[]) graph[3];
            System.out.println("values=" + ((boolean[]) graph[0])[1] + "/" + ((byte[]) graph[1])[0]
                    + "/" + ((short[]) graph[2])[0] + "/" + (int) chars[1] + "/" + ((int[]) graph[4])[2]
                    + "/" + ((long[]) graph[5])[1] + "/" + Float.isNaN(((float[]) graph[6])[2])
                    + "/" + Double.isNaN(((double[]) graph[7])[2]));
            int[][] ints = (int[][]) graph[8];
            String[][] words = (String[][]) graph[9];
            Member[] members = (Member[]) graph[11];
            Object[][] rows = (Object[][]) graph[12];
            System.out.println("identity=" + (ints[0] == graph[4]) + "/" + (words[0][0] == words[0][2])
                    + "/" + (((Signal[]) graph[10])[0] == signal)
                    + "/" + (members[0] == members[1]) + "/" + (members[0].owner == members)
                    + "/" + members[1].id + "/" + (rows[0] == rows) + "/" + (graph[13] == graph));
            Object again = in.readObject();
            Object shared = in.readObject();
            Object unshared = in.readObject();
            Object[] afterReset = (Object[]) in.readObject();
            System.out.println("handles=" + (again == graph) + "/" + (shared == graph[4])
                    + "/" + (shared != unshared) + "/" + (afterReset != graph)
                    + "/" + (afterReset[13] == afterReset) + "/" + (in.readObject() == Signal.class));
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] bytes = write();
        if (args.length != 0) {
            check(bytes);
        } else {
            System.out.write(bytes, 0, bytes.length);
            System.out.flush();
        }
    }
}
