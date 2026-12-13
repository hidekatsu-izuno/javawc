package binary;

// The comparison replaces these declarations after compiling the caller.
class Api {
    static String[] gone;
    int removed;
    static int first;
    int second;
    static int parse(String[][] values) { return 0; }
    void close() {}
    static void wasStatic() {}
    void wasVirtual() {}
    Api(int n) {}
    Api() {}
}
class Derived extends Api {
    void special() { super.wasVirtual(); }
}
interface Contract {
    void gone();
    void changed();
}
class FormerClass {
    static void call() {}
    void virtual() {}
}
interface FormerInterface {
    static void call() {}
    void virtual();
}

public class MemberResolutionProbe {
    static void report(LinkageError error) {
        System.out.println(error + " cause=" + error.getCause());
    }

    public static void main(String[] args) {
        Api api = new Api();
        try { System.out.println(Api.gone); } catch (LinkageError e) { report(e); }
        try { api.removed = 3; } catch (LinkageError e) { report(e); }
        try { Api.first = 3; } catch (LinkageError e) { report(e); }
        try { System.out.println(api.second); } catch (LinkageError e) { report(e); }
        try { Api.parse(null); } catch (LinkageError e) { report(e); }
        try { api.close(); } catch (LinkageError e) { report(e); }
        try { new Api(1); } catch (LinkageError e) { report(e); }
        try { Api.wasStatic(); } catch (LinkageError e) { report(e); }
        try { api.wasVirtual(); } catch (LinkageError e) { report(e); }
        try { new Derived().special(); } catch (LinkageError e) { report(e); }
        try { Derived.wasStatic(); } catch (LinkageError e) { report(e); }

        // Resolution errors precede the null receiver check.
        Derived derived = null;
        try { derived.wasVirtual(); } catch (LinkageError e) { report(e); }
        try { derived.second = 3; } catch (LinkageError e) { report(e); }
        Contract contract = null;
        try { contract.gone(); } catch (LinkageError e) { report(e); }
        try { contract.changed(); } catch (LinkageError e) { report(e); }
        FormerClass c = null;
        FormerInterface f = null;
        try { FormerClass.call(); } catch (LinkageError e) { report(e); }
        try { c.virtual(); } catch (LinkageError e) { report(e); }
        try { FormerInterface.call(); } catch (LinkageError e) { report(e); }
        try { f.virtual(); } catch (LinkageError e) { report(e); }
    }
}
