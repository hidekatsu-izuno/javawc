public class CastFailureProbe {
    static class A {}
    static class B {}
    interface Marker {}

    private static Object cast(Object value, int type) {
        switch (type) {
            case 0: return (B) value;
            case 1: return (Marker) value;
            case 2: return (String) value;
            case 3: return (String[]) value;
            case 4: return (int[][]) value;
            case 5: return (B[]) value;
            default: return (java.sql.Connection) value;
        }
    }

    public static void main(String[] args) {
        for (Object value : new Object[]{new A(), new Object(), new A[1], new int[1], null}) {
            for (int i = 0; i < 7; i++) {
                try {
                    System.out.println(cast(value, i));
                } catch (ClassCastException error) {
                    System.out.println(error.getMessage());
                }
            }
        }
    }
}
