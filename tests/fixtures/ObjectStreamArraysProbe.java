import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.FileOutputStream;
import java.io.InvalidObjectException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.Serializable;
import java.util.Arrays;

public class ObjectStreamArraysProbe {
    static final class Element implements Serializable {
        private static final long serialVersionUID = 43L;
        private final int id;
        private Element[] owner;

        Element(int id) {
            this.id = id;
        }
    }

    public static class Generate {
        public static void main(String[] args) throws Exception {
            String shared = new String("shared-名");
            int[] pair = {13, -29};
            Element member = new Element(17);
            Element[] elements = {member, member, null};
            member.owner = elements;
            Object[][] rows = new Object[1][];
            rows[0] = rows;
            Object[] graph = {
                new boolean[] {true, false, true},
                new byte[] {-128, -1, 0, 127},
                new short[] {-32768, -19, 32767},
                new char[] {0, 'Ω', 65535},
                pair,
                new long[] {Long.MIN_VALUE, 9000000000001L, Long.MAX_VALUE},
                new float[] {-0.0f, 1.375f, Float.NaN},
                new double[] {0.125, Double.NEGATIVE_INFINITY, Double.NaN},
                new int[][] {pair, null, new int[0]},
                new String[][] {{shared, null, shared}, null},
                elements,
                rows,
                null,
                new CharSequence[][][] {{{shared}, null}},
            };
            graph[12] = graph;
            try (ObjectOutputStream out = new ObjectOutputStream(new FileOutputStream(args[0]))) {
                out.writeObject(graph);
                out.writeObject(graph);
                out.reset();
                out.writeObject(graph);
                out.reset();
                int[] unshared = {73};
                out.writeObject(unshared);
                out.writeObject(unshared);
            }
        }
    }

    public static void main(String[] args) throws Exception {
        try (ObjectInputStream in = new ObjectInputStream(
                ObjectStreamArraysProbe.class.getResourceAsStream("/arrays.bin"))) {
            Object[] graph = (Object[]) in.readObject();
            char[] chars = (char[]) graph[3];
            System.out.println("small=" + Arrays.toString((boolean[]) graph[0]) + "/"
                    + Arrays.toString((byte[]) graph[1]) + "/" + Arrays.toString((short[]) graph[2])
                    + "/" + (int) chars[0] + "/" + (int) chars[1] + "/" + (int) chars[2]);
            System.out.println("large=" + Arrays.toString((int[]) graph[4]) + "/"
                    + Arrays.toString((long[]) graph[5]) + "/" + Arrays.toString((float[]) graph[6])
                    + "/" + Arrays.toString((double[]) graph[7]));
            int[][] integers = (int[][]) graph[8];
            String[][] strings = (String[][]) graph[9];
            Element[] elements = (Element[]) graph[10];
            Object[][] rows = (Object[][]) graph[11];
            System.out.println("nested=" + (integers[0] == graph[4]) + "/" + (integers[1] == null)
                    + "/" + integers[2].length + "/" + (strings[0][0] == strings[0][2])
                    + "/" + (strings[0][1] == null) + "/" + (strings[1] == null));
            System.out.println("cycles=" + (elements[0] == elements[1]) + "/"
                    + (elements[0].owner == elements) + "/" + elements[0].id + "/"
                    + (elements[2] == null) + "/" + (rows[0] == rows) + "/" + (graph[12] == graph));
            Object[] dynamic = (Object[]) graph[13];
            Object[] dynamicRow = (Object[]) dynamic[0];
            Object[] dynamicLeaf = (Object[]) dynamicRow[0];
            System.out.println("dynamic=" + dynamic.getClass().getName() + "/"
                    + dynamicRow.getClass().getName() + "/" + dynamicLeaf.getClass().getName()
                    + "/" + (dynamicLeaf[0] == strings[0][0]) + "/" + (dynamicRow[1] == null));
            System.out.println("backref=" + (graph == in.readObject()));
            Object[] fresh = (Object[]) in.readObject();
            System.out.println("reset=" + (fresh != graph) + "/" + (fresh[12] == fresh));
            System.out.println("unshared=" + ((int[]) in.readUnshared())[0]);
            try {
                in.readObject();
            } catch (InvalidObjectException expected) {
                System.out.println(expected.getMessage());
            }
        }

        for (int mode = 0; mode < 8; mode++) {
            try {
                System.out.println(mode + "/" + Arrays.toString((int[]) malformed(mode).readObject()));
            } catch (Exception expected) {
                String detail = expected instanceof NullPointerException ? "" : "/" + expected.getMessage();
                System.out.println(mode + "/" + expected.getClass().getName() + detail);
            }
        }
    }

    private static ObjectInputStream malformed(int mode) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        DataOutputStream out = new DataOutputStream(bytes);
        out.writeShort(0xaced);
        out.writeShort(5);
        out.writeByte(mode == 2 ? 0x73 : 0x75);
        if (mode == 3) {
            out.writeByte(0x70);
        } else {
            String name = mode == 4 ? "[V" : mode == 5 ? "[Ljava.lang.String;"
                    : mode == 6 ? Element.class.getName() : mode == 7 ? "[B" : "[I";
            descriptor(out, name, mode == 6 ? 43L : 5L);
        }
        if (mode != 2) {
            out.writeInt(mode == 0 ? 2 : mode == 1 ? -1 : mode == 5 ? 1 : mode == 7 ? 4 : 0);
        }
        if (mode == 0) {
            out.writeInt(12);
            out.writeInt(-17);
        } else if (mode == 5) {
            out.writeByte(0x75);
            descriptor(out, "[I", 0L);
            out.writeInt(0);
        } else if (mode == 7) {
            out.writeByte(5);
            out.writeByte(7);
        }
        return new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()));
    }

    private static void descriptor(DataOutputStream out, String name, long uid) throws Exception {
        out.writeByte(0x72);
        out.writeUTF(name);
        out.writeLong(uid);
        out.writeByte(2);
        out.writeShort(0);
        out.writeByte(0x78);
        out.writeByte(0x70);
    }
}
