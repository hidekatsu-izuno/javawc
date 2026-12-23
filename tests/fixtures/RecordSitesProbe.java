import java.lang.invoke.*;

public class RecordSitesProbe {
    private int n = 40;
    public static int value(RecordSitesProbe self) { return ++self.n; }

    public static Object resolve(MethodHandles.Lookup caller, String name, Class<?> type) throws Exception {
        System.out.println("resolve " + name);
        if (type == String.class) return "resolved";
        return caller.findStatic(RecordSitesProbe.class, "value",
                MethodType.methodType(int.class, RecordSitesProbe.class));
    }

    private String invoke(int n) {
        return switch (n) {
            case 0 -> RecordSites.call0(this);
            case 1 -> RecordSites.call1(this);
            case 2 -> RecordSites.call2(this);
            case 3 -> RecordSites.call3(this);
            case 4 -> RecordSites.call4(this);
            case 5 -> RecordSites.call5(this);
            case 6 -> RecordSites.call6(this);
            default -> RecordSites.call7(this);
        };
    }

    public static void main(String[] args) {
        var receiver = new RecordSitesProbe();
        for (int i = 0; i < 8; i++) {
            for (int j = 0; j < 2; j++) {
                try {
                    System.out.println(receiver.invoke(i));
                } catch (LinkageError e) {
                    System.out.println(i + " " + e.getClass().getName() + " "
                            + (e.getCause() == null ? "-" : e.getCause().getClass().getName()));
                }
            }
        }
    }
}
