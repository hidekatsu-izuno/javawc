import java.util.Arrays;
import java.util.List;
import javax.lang.model.element.ModuleElement;
import javax.lang.model.element.ModuleElement.*;
import javax.lang.model.element.TypeElement;
import javax.lang.model.element.UnknownDirectiveException;
import javax.lang.model.util.ElementFilter;

public class ModelDirectivesProbe {
    static final class Requirement implements RequiresDirective {
        public DirectiveKind getKind() { return DirectiveKind.REQUIRES; }
        public boolean isStatic() { return false; }
        public boolean isTransitive() { return true; }
        public ModuleElement getDependency() { return null; }
        public <R,P> R accept(DirectiveVisitor<R,P> visitor, P arg) { return visitor.visitRequires(this, arg); }
    }
    static final class Use implements UsesDirective {
        public DirectiveKind getKind() { return DirectiveKind.USES; }
        public TypeElement getService() { return null; }
        public <R,P> R accept(DirectiveVisitor<R,P> visitor, P arg) { return visitor.visitUses(this, arg); }
        public String toString() { return "uses"; }
    }
    static final class Inconsistent implements Directive {
        public DirectiveKind getKind() { return DirectiveKind.USES; }
        public <R,P> R accept(DirectiveVisitor<R,P> visitor, P arg) { return visitor.visitUnknown(this, arg); }
    }
    static final class Visitor implements DirectiveVisitor<String,String> {
        public String visitExports(ExportsDirective d, String arg) { return "exports"; }
        public String visitOpens(OpensDirective d, String arg) { return "opens"; }
        public String visitUses(UsesDirective d, String arg) { return "uses-" + arg; }
        public String visitProvides(ProvidesDirective d, String arg) { return "provides"; }
        public String visitRequires(RequiresDirective d, String arg) { return "requires-" + d.isTransitive() + "-" + arg; }
    }
    public static void main(String[] args) {
        System.out.println(Arrays.toString(DirectiveKind.values()));
        Visitor visitor = new Visitor();
        Requirement requirement = new Requirement();
        Use use = new Use();
        System.out.println(visitor.visit(requirement, "arg"));
        System.out.println(visitor.visit(use));
        List<Directive> list = Arrays.asList(use, requirement, use);
        System.out.println(ElementFilter.requiresIn(list).get(0) == requirement);
        System.out.println(ElementFilter.usesIn(list).size());
        System.out.println(ElementFilter.opensIn(list).size());
        System.out.println(ElementFilter.exportsIn(list).size());
        System.out.println(ElementFilter.providesIn(list).size());
        try {
            ElementFilter.usesIn(Arrays.asList(new Inconsistent()));
        } catch (ClassCastException expected) {
            System.out.println("inconsistent kind");
        }
        try {
            visitor.visitUnknown(use, "future");
        } catch (UnknownDirectiveException ex) {
            System.out.println(ex.getUnknownDirective() == use);
            System.out.println(ex.getArgument());
            System.out.println(ex.getMessage());
        }
    }
}
