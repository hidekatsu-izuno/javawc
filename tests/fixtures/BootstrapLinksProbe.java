public class BootstrapLinksProbe {
    static String invoke(int target) {
        switch (target) {
            case 0: return BootstrapLinks.call0();
            case 1: return BootstrapLinks.call1();
            case 2: return BootstrapLinks.call2();
            case 3: return BootstrapLinks.call3();
            case 4: return BootstrapLinks.call4();
            case 5: return BootstrapLinks.call5();
            default: return "ready";
        }
    }

    public static void main(String[] args) {
        System.out.println(invoke(-1));
        for (int i = 0; i < 6; i++) {
            for (int attempt = 0; attempt < 2; attempt++) {
                try {
                    System.out.println(invoke(i));
                } catch (LinkageError error) {
                    System.out.println(i + " " + error.getClass().getName());
                }
            }
        }
        System.out.println(invoke(-1));
    }
}
