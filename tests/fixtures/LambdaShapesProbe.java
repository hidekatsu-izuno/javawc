public class LambdaShapesProbe {
    public interface Marker extends java.io.Serializable {}
    static int calls;
    public static void increment() { calls++; }
    public static void nothing() {}
    public static int number() { return 5; }
    public static long wide() { return 6L; }
    public static void take(long value) {}
    public void instance() {}

    public static void main(String[] args) {
        Runnable marked = LambdaShapes.marked();
        System.out.println(marked instanceof Marker);
        System.out.println(marked instanceof java.io.Serializable);
        System.out.println(marked.getClass().getInterfaces().length);
        marked.run();
        System.out.println(calls);
        for (int i = 0; i < 34; i++) {
            for (int n = 0; n < 2; n++) {
                try {
                    switch (i) {
                        case 0: LambdaShapes.call0(); break;
                        case 1: LambdaShapes.call1(); break;
                        case 2: LambdaShapes.call2(); break;
                        case 3: LambdaShapes.call3(); break;
                        case 4: LambdaShapes.call4(); break;
                        case 5: LambdaShapes.call5(); break;
                        case 6: LambdaShapes.call6(); break;
                        case 7: LambdaShapes.call7(); break;
                        case 8: LambdaShapes.call8(); break;
                        case 9: LambdaShapes.call9(); break;
                        case 10: LambdaShapes.call10(); break;
                        case 11: LambdaShapes.call11(); break;
                        case 12: LambdaShapes.call12(); break;
                        case 13: LambdaShapes.call13(); break;
                        case 14: LambdaShapes.call14(); break;
                        case 15: LambdaShapes.call15(); break;
                        case 16: LambdaShapes.call16(); break;
                        case 17: LambdaShapes.call17(); break;
                        case 18: LambdaShapes.call18(); break;
                        case 19: LambdaShapes.call19(); break;
                        case 20: LambdaShapes.call20(); break;
                        case 21: LambdaShapes.call21(); break;
                        case 22: LambdaShapes.call22(); break;
                        case 23: LambdaShapes.call23(); break;
                        case 24: LambdaShapes.call24(); break;
                        case 25: LambdaShapes.call25(); break;
                        case 26: LambdaShapes.call26(); break;
                        case 27: LambdaShapes.call27(); break;
                        case 28: LambdaShapes.call28(); break;
                        case 29: LambdaShapes.call29(); break;
                        case 30: LambdaShapes.call30(); break;
                        case 31: LambdaShapes.call31(); break;
                        case 32: LambdaShapes.call32(); break;
                        case 33: LambdaShapes.call33(); break;
                    }
                    System.out.println("linked");
                } catch (BootstrapMethodError error) {
                    Throwable cause = error.getCause();
                    System.out.println(cause == null ? "null"
                            : cause.getClass().getName() + ": " + cause.getMessage());
                }
            }
        }
    }
}
