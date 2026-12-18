import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.groups.Default;
import jakarta.validation.metadata.*;
import jakarta.validation.metadata.ElementDescriptor.ConstraintFinder;
import java.lang.annotation.ElementType;
import java.util.*;

public class ValidationFinderProbe {
    interface More {}
    interface All extends More, Default {}
    @GroupSequence({Default.class,More.class}) interface Ordered {}
    static class Parent {
        @NotBlank(message="base") String name;
        @NotNull(message="same") String repeated;
        List<@NotNull(message="item") String> tags;
    }
    static class Form extends Parent {
        @Size(min=2, message="field", groups=More.class) String name;
        @NotNull(message="same") String repeated;
        @NotNull(message="getter") public String getName() {throw new AssertionError();}
    }
    @GroupSequence({Staged.class,More.class})
    static class Staged {
        @NotNull(message="first") @Size(min=1,groups=More.class,message="second") String name;
    }
    static void show(String label, ConstraintFinder f) {
        List<String> rows=new ArrayList<>();
        for (ConstraintDescriptor<?> c:f.getConstraintDescriptors()) rows.add(c.getMessageTemplate());
        Collections.sort(rows);
        System.out.println(label+" "+f.hasConstraints()+" "+rows);
    }
    public static void main(String[] args) {
        try(ValidatorFactory factory=Validation.buildDefaultValidatorFactory()) {
            Validator validator=factory.getValidator();
            System.out.println(Arrays.toString(Scope.values()));
            BeanDescriptor info=validator.getConstraintsForClass(Form.class);
            PropertyDescriptor p=info.getConstraintsForProperty("name");
            show("bean",info.findConstraints());
            show("all",p.findConstraints().lookingAt(Scope.HIERARCHY));
            show("local",p.findConstraints().lookingAt(Scope.LOCAL_ELEMENT));
            show("fields",p.findConstraints().declaredOn(ElementType.FIELD));
            show("method",p.findConstraints().declaredOn(ElementType.METHOD));
            show("empty",p.findConstraints().declaredOn());
            show("others",p.findConstraints().declaredOn(ElementType.TYPE_USE,ElementType.TYPE));
            show("default",p.findConstraints().unorderedAndMatchingGroups(Default.class));
            show("inherited",p.findConstraints().unorderedAndMatchingGroups(All.class));
            show("sequence",p.findConstraints().unorderedAndMatchingGroups(Ordered.class));
            show("mixed",p.findConstraints().unorderedAndMatchingGroups(More.class,Default.class));
            ConstraintFinder find=p.findConstraints();
            find.lookingAt(Scope.LOCAL_ELEMENT).declaredOn(ElementType.FIELD).unorderedAndMatchingGroups(Default.class);
            show("none",find);
            show("replaced",find.unorderedAndMatchingGroups(More.class));
            show("reset",find.declaredOn(ElementType.FIELD,ElementType.METHOD).unorderedAndMatchingGroups());
            show("independent",p.findConstraints());
            ElementType[] kinds={ElementType.FIELD};
            Class<?>[] groups={More.class};
            ConstraintFinder snapshot=p.findConstraints().declaredOn(kinds).unorderedAndMatchingGroups(groups);
            kinds[0]=ElementType.METHOD;
            groups[0]=Default.class;
            show("copied",snapshot);
            PropertyDescriptor repeated=info.getConstraintsForProperty("repeated");
            show("repeat",repeated.findConstraints());
            // The reference alternates between zero and one match. Run with an argument for diagnosis.
            if (args.length>0) show("repeatLocal",repeated.findConstraints().lookingAt(Scope.LOCAL_ELEMENT));
            for(ContainerElementTypeDescriptor d:info.getConstraintsForProperty("tags").getConstrainedContainerElementTypes()){
                show("element",d.findConstraints().declaredOn(ElementType.TYPE_USE));
                show("elementField",d.findConstraints().declaredOn(ElementType.FIELD));
                show("elementLocal",d.findConstraints().lookingAt(Scope.LOCAL_ELEMENT));
            }
            show("redefined",validator.getConstraintsForClass(Staged.class).getConstraintsForProperty("name")
                .findConstraints().unorderedAndMatchingGroups(Default.class));
        }
    }
}
