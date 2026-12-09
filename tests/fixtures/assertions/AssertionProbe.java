import java.util.logging.Level;
import test.assertions.Cases;
import test.assertions.deep.Leaf;

public final class AssertionProbe {
    private static final class Before {
        static boolean enabled() {
            boolean result = false;
            assert result = true;
            return result;
        }
    }

    private static final class After {
        static boolean enabled() {
            boolean result = false;
            assert result = true;
            return result;
        }
    }

    private static void statuses(String label) {
        System.out.println(label
            + " " + AssertionProbe.class.desiredAssertionStatus()
            + " " + Before.class.desiredAssertionStatus()
            + " " + Before[].class.desiredAssertionStatus()
            + " " + Cases.class.desiredAssertionStatus()
            + " " + Cases.exact().desiredAssertionStatus()
            + " " + Leaf.class.desiredAssertionStatus()
            + " " + Leaf.neighbor().desiredAssertionStatus()
            + " " + String.class.desiredAssertionStatus()
            + " " + String[].class.desiredAssertionStatus()
            + " " + int.class.desiredAssertionStatus()
            + " " + void.class.desiredAssertionStatus()
            + " " + Level.class.desiredAssertionStatus());
    }

    public static void main(String[] args) {
        statuses("initial");
        System.out.println("before " + Before.enabled());
        System.out.println("initial condition " + Cases.initialAssertion());
        ClassLoader loader = AssertionProbe.class.getClassLoader();

        ClassLoader unrelated = new ClassLoader(loader) {};
        unrelated.setDefaultAssertionStatus(true);
        unrelated.setClassAssertionStatus("test.assertions.Cases", false);
        unrelated.setPackageAssertionStatus(null, true);
        statuses("unrelated");

        loader.setPackageAssertionStatus("unrelated.pkg", true);
        statuses("materialized");
        loader.setDefaultAssertionStatus(true);
        statuses("default");
        loader.setPackageAssertionStatus(null, false);
        loader.setPackageAssertionStatus("", true);
        loader.setPackageAssertionStatus("test.assertions", true);
        loader.setPackageAssertionStatus("test.assertions.deep", false);
        loader.setClassAssertionStatus("test.assertions.Cases", false);
        loader.setClassAssertionStatus("test.assertions.deep.Leaf", true);
        loader.setClassAssertionStatus(Before[].class.getName(), true);
        statuses("overrides");
        System.out.println("first uses " + Cases.exerciseExact() + " " + Leaf.exercise()
            + " " + Leaf.exerciseNeighbor() + " " + After.enabled());

        loader.setDefaultAssertionStatus(false);
        loader.setClassAssertionStatus("test.assertions.Exact", false);
        statuses("updated");
        System.out.println("cached " + Cases.exerciseExact() + " "
            + Cases.initialAssertion() + " " + Before.enabled());
        loader.clearAssertionStatus();
        statuses("cleared");
        System.out.println("final uses " + Cases.exerciseExact() + " " + Leaf.exercise()
            + " " + Leaf.exerciseNeighbor() + " " + Cases.exerciseFresh());
        System.out.println("recursive initialization " + AssertionChild.earlyAssertion());
    }
}

class AssertionParent {
    static {
        AssertionChild.checkDuringInitialization();
    }
}

final class AssertionChild extends AssertionParent {
    private static boolean ran;

    static void checkDuringInitialization() {
        assert ran = true;
    }

    static boolean earlyAssertion() {
        return ran;
    }
}
