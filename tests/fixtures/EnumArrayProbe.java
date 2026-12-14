enum Stage {
    READY, ACTIVE { int code() { return -99; } }, DONE;
    int code() { return ordinal() + 10; }
}

public class EnumArrayProbe {
    enum Nested { ONLY }

    static Nested nested(Nested value) {
        Nested[] a = new Nested[1];
        a[0] = value;
        return a[0];
    }

    static int scan(int n, Stage a, Stage b, Stage c) {
        Stage[] values = new Stage[n];
        for (int i = 0; i < n; i++) {
            switch (i & 3) {
                case 0: values[i] = a; break;
                case 1: values[i] = b; break;
                case 2: values[i] = c; break;
            }
            if ((i & 7) == 1) values[i] = null;
        }
        int sum = 1;
        for (int i = n - 1; i >= 0; i--) {
            Stage item = values[i];
            sum = sum * 31 + (item == null ? 0 : item.code());
            if (item == b) sum++;
        }
        return sum;
    }

    static Stage read(long ignored, Stage a, Stage b, int index) {
        Stage[] values = new Stage[32];
        values[0] = a;
        values[1] = b;
        values[2] = b;
        values[2] = null;
        return values[index];
    }

    static int unchanged(Stage a) {
        Stage[] values = new Stage[2];
        values[0] = a;
        a = Stage.DONE;
        values[1] = a;
        return values[0].code() + values[1].code();
    }

    static boolean escaped(Stage a) {
        Stage[] values = new Stage[2];
        values[0] = a;
        Object[] alias = values;
        alias[0] = Stage.ACTIVE;
        return values[0] == Stage.ACTIVE && values.getClass() == Stage[].class;
    }

    public static void main(String[] args) {
        for (int n : new int[]{0,1,2,3,7,16,257,65536}) {
            System.out.println(scan(n, Stage.READY, Stage.ACTIVE, Stage.DONE));
            System.out.println(scan(n, Stage.DONE, null, Stage.DONE));
            System.out.println(scan(n, Stage.ACTIVE, Stage.ACTIVE, null));
        }
        System.out.println(read(0L, Stage.READY, Stage.ACTIVE, 1) == Stage.ACTIVE);
        System.out.println(read(0L, Stage.READY, Stage.ACTIVE, 2) == null);
        System.out.println(read(0L, null, Stage.ACTIVE, 0) == null);
        System.out.println(nested(Nested.ONLY) == Nested.ONLY);
        System.out.println(unchanged(Stage.READY));
        System.out.println(escaped(Stage.DONE));
        try { read(0L, Stage.READY, Stage.ACTIVE, 32); }
        catch (ArrayIndexOutOfBoundsException ex) { System.out.println("bounds"); }
        try { scan(-1, null, null, null); }
        catch (NegativeArraySizeException ex) { System.out.println("negative"); }
    }
}
