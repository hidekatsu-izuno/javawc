import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.util.EnumSet;

public class SerializedEnumSetProbe {
    public static void main(String[] args) throws Exception {
        if (args[0].equals("emit")) {
            EnumSet<Small> regular = EnumSet.of(Small.D, Small.B, Small.A);
            EnumSet<Big> jumbo = EnumSet.of(Big.B69, Big.B02, Big.B63, Big.B64);
            EnumSet<Small> empty = EnumSet.noneOf(Small.class);
            try (ObjectOutputStream out = new ObjectOutputStream(System.out)) {
                out.writeObject(new Object[] {regular, jumbo, empty, EnumSet.noneOf(None.class),
                    EnumSet.noneOf(Big.class), jumbo, regular, empty, Small.B, Big.B69});
            }
        } else {
            try (ObjectInputStream in = new ObjectInputStream(System.in)) {
                check((Object[]) in.readObject());
            }
        }
    }

    @SuppressWarnings({"rawtypes", "unchecked"})
    private static void check(Object[] values) {
        EnumSet<Small> regular = (EnumSet<Small>) values[0];
        EnumSet<Big> jumbo = (EnumSet<Big>) values[1];
        EnumSet<Small> empty = (EnumSet<Small>) values[2];
        EnumSet none = (EnumSet) values[3];
        EnumSet<Big> emptyJumbo = (EnumSet<Big>) values[4];
        System.out.println("regular=" + regular.getClass().getName() + "/" + regular);
        System.out.println("jumbo=" + jumbo.getClass().getName() + "/" + jumbo);
        System.out.println("identity=" + (jumbo == values[5]) + "/" + (regular == values[6]) + "/"
                + (empty == values[7]) + "/" + (Small.B == values[8]) + "/" + (Big.B69 == values[9]));
        System.out.println("empty=" + empty + "/" + none + "/" + emptyJumbo);
        try {
            none.add(Small.B);
            throw new AssertionError("zero-constant EnumSet lost its element type");
        } catch (ClassCastException expected) {
            System.out.println(expected.getClass().getName());
        }
        empty.add(Small.C);
        emptyJumbo.add(Big.B68);
        jumbo.remove(Big.B64);
        System.out.println("changed=" + empty + "/" + emptyJumbo + "/" + jumbo);
    }

    private enum Small {
        A, B, C, D
    }

    private enum None {}

    private enum Big {
        B00, B01, B02, B03, B04, B05, B06, B07, B08, B09,
        B10, B11, B12, B13, B14, B15, B16, B17, B18, B19,
        B20, B21, B22, B23, B24, B25, B26, B27, B28, B29,
        B30, B31, B32, B33, B34, B35, B36, B37, B38, B39,
        B40, B41, B42, B43, B44, B45, B46, B47, B48, B49,
        B50, B51, B52, B53, B54, B55, B56, B57, B58, B59,
        B60, B61, B62, B63, B64, B65, B66, B67, B68, B69
    }
}
