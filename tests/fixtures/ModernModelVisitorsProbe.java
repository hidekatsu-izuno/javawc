import javax.lang.model.element.*;
import javax.lang.model.util.*;

public class ModernModelVisitorsProbe {
    static final class Modules extends SimpleElementVisitor9<String, String> {
        Modules() { super("module"); }
    }
    static final class Records extends SimpleElementVisitor14<String, String> {
        Records() { super("record"); }
    }
    static final class AnnotationValues extends SimpleAnnotationValueVisitor14<String, String> {
        AnnotationValues() { super("value"); }
    }
    public static void main(String[] args) {
        Modules visitor = new Modules();
        System.out.println(visitor.visitModule(null, "arg"));
        try {
            visitor.visitRecordComponent(null, "arg");
        } catch (UnknownElementException expected) {
            System.out.println(expected.getArgument());
            System.out.println(expected.getUnknownElement() == null);
        }
        System.out.println(new Records().visitRecordComponent(null, "arg"));
        System.out.println(new AnnotationValues().visitInt(7, "arg"));
    }
}
