package app;

class Child extends api.Base {}
class Implementation implements api.Face {}
interface Subinterface extends api.Face {}

public class SupertypeAccessProbe {
    static void report(LinkageError error) {
        System.out.println(error + " cause=" + error.getCause());
    }

    public static void main(String[] args) throws Exception {
        for (String name : args) {
            try { System.out.println(Class.forName("app." + name)); }
            catch (LinkageError error) { report(error); }
            try { System.out.println(SupertypeAccessProbe.class.getClassLoader().loadClass("app." + name)); }
            catch (LinkageError error) { report(error); }
        }
        try { System.out.println(api.Base.class); }
        catch (LinkageError error) { report(error); }
        try { System.out.println(api.Base.value); }
        catch (LinkageError error) { report(error); }
        try { System.out.println(new Child().getClass()); }
        catch (LinkageError error) { report(error); }
        try { System.out.println(new Implementation().getClass()); }
        catch (LinkageError error) { report(error); }
    }
}
