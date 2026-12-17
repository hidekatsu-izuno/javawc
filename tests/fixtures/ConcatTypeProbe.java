import java.lang.invoke.MethodHandles;

public class ConcatTypeProbe {
    private final String name;
    ConcatTypeProbe(String name) { this.name = name; }
    public static Object resolve(MethodHandles.Lookup lookup, String name, Class<?> type) {
        System.out.println("resolve " + name);
        return new ConcatTypeProbe(name);
    }
    public String toString() {
        System.out.println("render");
        if (name.equals("broken")) throw new IllegalStateException("render failed");
        return "text";
    }
    static void run(int i) {
        switch (i) {
            case 0: ConcatTypes.result0(); break;
            case 1: ConcatTypes.result1(); break;
            case 2: ConcatTypes.result2(); break;
            case 3: ConcatTypes.result3(); break;
            case 4: ConcatTypes.result4(); break;
            case 5: ConcatTypes.result5(); break;
            case 6: ConcatTypes.result6(); break;
            case 7: ConcatTypes.slots200(); break;
            case 8: ConcatTypes.slots201(); break;
            case 9: ConcatTypes.slots202(); break;
            case 10: ConcatTypes.invalid(); break;
            case 11: ConcatTypes.missing(); break;
            case 12: ConcatTypes.extra(); break;
            case 13: ConcatTypes.throwing(); break;
        }
    }
    public static void main(String[] args) {
        for (int i = 0; i < 14; i++) {
            for (int retry = 0; retry < 2; retry++) {
                try {
                    run(i);
                    System.out.println(i + " ok");
                } catch (BootstrapMethodError error) {
                    System.out.println(i + " " + error.getCause());
                }
            }
        }
    }
}
