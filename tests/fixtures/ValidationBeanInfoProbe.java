import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.groups.ConvertGroup;
import jakarta.validation.metadata.*;
import java.util.*;

public class ValidationBeanInfoProbe {
    interface Detailed {}
    static class Base {
        @NotNull String name;
        @Valid @ConvertGroup(to=Detailed.class) Nested nested;
    }
    static class Nested {
        @Min(1) int count;
    }
    static class Form extends Base {
        @Size(min=3) public String getName() {throw new AssertionError();}
        List<@NotBlank String> entries;
        Map<@NotBlank String,List<@Valid Nested>> children;
        String unmarked;
    }
    static void elements(ContainerDescriptor parent,String path,List<String> rows) {
        for(ContainerElementTypeDescriptor child : parent.getConstrainedContainerElementTypes()) {
            String name=path+"["+child.getTypeArgumentIndex()+"]";
            rows.add(name+" "+child.getContainerClass()+" "+child.getElementClass()+" "+
                child.hasConstraints()+" "+child.isCascaded());
            elements(child,name,rows);
        }
    }
    static void show(Validator v,Class<?> type) {
        BeanDescriptor info=v.getConstraintsForClass(type);
        System.out.println(info.getElementClass()+" "+info.isBeanConstrained()+" "+info.hasConstraints());
        System.out.println(info.getConstraintsForProperty("unmarked")==null);
        List<String> rows=new ArrayList<>();
        for (PropertyDescriptor p:info.getConstrainedProperties()) {
            if(p!=info.getConstraintsForProperty(p.getPropertyName())) throw new AssertionError();
            List<String> constraints=new ArrayList<>();
            for (ConstraintDescriptor<?> d:p.getConstraintDescriptors())
                constraints.add(d.getAnnotation().annotationType().getSimpleName());
            Collections.sort(constraints);
            rows.add(p.getPropertyName()+" "+p.getElementClass()+" "+p.hasConstraints()+" "+p.isCascaded()+" "+constraints);
            elements(p,p.getPropertyName(),rows);
            for (GroupConversionDescriptor g:p.getGroupConversions())
                rows.add(g.getFrom()+" -> "+g.getTo());
        }
        Collections.sort(rows);
        for(String row:rows) System.out.println(row);
    }
    public static void main(String[] args) {
        try (ValidatorFactory factory=Validation.buildDefaultValidatorFactory()) {
            Validator v=factory.getValidator();
            show(v,Form.class);
            show(v,Nested.class);
            show(v,Object.class);
            try {v.getConstraintsForClass(null);}
            catch(IllegalArgumentException e) {System.out.println("null");}
        }
    }
}
