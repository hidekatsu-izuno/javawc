//! Generic signatures for Jakarta Validation 3.1 reflection and virtual class files.
pub(super) fn method(owner: &str, name: &str, descriptor: &str) -> Option<&'static str> {
    Some(match (owner, name) {
        ("Validation", "byProvider") => "<T::Ljakarta/validation/Configuration<TT;>;U::Ljakarta/validation/spi/ValidationProvider<TT;>;>(Ljava/lang/Class<TU;>;)Ljakarta/validation/bootstrap/ProviderSpecificBootstrap<TT;>;",
        ("ValidationProviderResolver", "getValidationProviders") => "()Ljava/util/List<Ljakarta/validation/spi/ValidationProvider<*>;>;",
        ("bootstrap/ProviderSpecificBootstrap", "providerResolver") => "(Ljakarta/validation/ValidationProviderResolver;)Ljakarta/validation/bootstrap/ProviderSpecificBootstrap<TT;>;",
        ("bootstrap/ProviderSpecificBootstrap", "configure") => "()TT;",
        ("spi/ValidationProvider", "createGenericConfiguration") => "(Ljakarta/validation/spi/BootstrapState;)Ljakarta/validation/Configuration<*>;",
        ("spi/ValidationProvider", "createSpecializedConfiguration") => "(Ljakarta/validation/spi/BootstrapState;)TT;",
        ("spi/ConfigurationState", "getMappingStreams") => "()Ljava/util/Set<Ljava/io/InputStream;>;",
        ("spi/ConfigurationState", "getValueExtractors") => "()Ljava/util/Set<Ljakarta/validation/valueextraction/ValueExtractor<*>;>;",
        ("spi/ConfigurationState", "getProperties") => "()Ljava/util/Map<Ljava/lang/String;Ljava/lang/String;>;",
        ("Configuration", "addMapping") => "(Ljava/io/InputStream;)TT;",
        ("Configuration", "addProperty") => "(Ljava/lang/String;Ljava/lang/String;)TT;",
        ("Configuration", "traversableResolver") => "(Ljakarta/validation/TraversableResolver;)TT;",
        ("TraversableResolver","isReachable"|"isCascadable") => "(Ljava/lang/Object;Ljakarta/validation/Path$Node;Ljava/lang/Class<*>;Ljakarta/validation/Path;Ljava/lang/annotation/ElementType;)Z",
        ("bootstrap/GenericBootstrap", "configure") => "()Ljakarta/validation/Configuration<*>;",
        ("Configuration", "ignoreXmlConfiguration") => "()TT;",
        (
            "BootstrapConfiguration",
            "getValueExtractorClassNames" | "getConstraintMappingResourcePaths",
        ) => "()Ljava/util/Set<Ljava/lang/String;>;",
        ("BootstrapConfiguration", "getDefaultValidatedExecutableTypes") => {
            "()Ljava/util/Set<Ljakarta/validation/executable/ExecutableType;>;"
        }
        ("BootstrapConfiguration", "getProperties") => {
            "()Ljava/util/Map<Ljava/lang/String;Ljava/lang/String;>;"
        }
        ("Configuration", "addValueExtractor") => {
            "(Ljakarta/validation/valueextraction/ValueExtractor<*>;)TT;"
        }
        ("Configuration", "constraintValidatorFactory") => {
            "(Ljakarta/validation/ConstraintValidatorFactory;)TT;"
        }
        ("Configuration", "parameterNameProvider") => {
            "(Ljakarta/validation/ParameterNameProvider;)TT;"
        }
        ("Configuration", "messageInterpolator") => "(Ljakarta/validation/MessageInterpolator;)TT;",
        ("MessageInterpolator$Context", "unwrap") => {
            "<T:Ljava/lang/Object;>(Ljava/lang/Class<TT;>;)TT;"
        }
        ("Configuration", "clockProvider") => "(Ljakarta/validation/ClockProvider;)TT;",
        ("ValidatorContext", "addValueExtractor") => {
            "(Ljakarta/validation/valueextraction/ValueExtractor<*>;)Ljakarta/validation/ValidatorContext;"
        }
        ("executable/ExecutableValidator", "validateParameters") => {
            "<T:Ljava/lang/Object;>(TT;Ljava/lang/reflect/Method;[Ljava/lang/Object;[Ljava/lang/Class<*>;)Ljava/util/Set<Ljakarta/validation/ConstraintViolation<TT;>;>;"
        }
        ("executable/ExecutableValidator", "validateReturnValue") => {
            "<T:Ljava/lang/Object;>(TT;Ljava/lang/reflect/Method;Ljava/lang/Object;[Ljava/lang/Class<*>;)Ljava/util/Set<Ljakarta/validation/ConstraintViolation<TT;>;>;"
        }
        ("executable/ExecutableValidator", "validateConstructorParameters") => {
            "<T:Ljava/lang/Object;>(Ljava/lang/reflect/Constructor<+TT;>;[Ljava/lang/Object;[Ljava/lang/Class<*>;)Ljava/util/Set<Ljakarta/validation/ConstraintViolation<TT;>;>;"
        }
        ("executable/ExecutableValidator", "validateConstructorReturnValue") => {
            "<T:Ljava/lang/Object;>(Ljava/lang/reflect/Constructor<+TT;>;TT;[Ljava/lang/Class<*>;)Ljava/util/Set<Ljakarta/validation/ConstraintViolation<TT;>;>;"
        }
        ("Path$MethodNode" | "Path$ConstructorNode", "getParameterTypes") => {
            "()Ljava/util/List<Ljava/lang/Class<*>;>;"
        }
        ("metadata/ConstraintDescriptor", "getAnnotation") => "()TT;",
        ("metadata/ConstraintDescriptor", "getGroups") => "()Ljava/util/Set<Ljava/lang/Class<*>;>;",
        ("metadata/ConstraintDescriptor", "getPayload") => {
            "()Ljava/util/Set<Ljava/lang/Class<+Ljakarta/validation/Payload;>;>;"
        }
        ("metadata/ConstraintDescriptor", "getConstraintValidatorClasses") => {
            "()Ljava/util/List<Ljava/lang/Class<+Ljakarta/validation/ConstraintValidator<TT;*>;>;>;"
        }
        ("metadata/ConstraintDescriptor", "getAttributes") => {
            "()Ljava/util/Map<Ljava/lang/String;Ljava/lang/Object;>;"
        }
        ("metadata/ConstraintDescriptor", "getComposingConstraints") => {
            "()Ljava/util/Set<Ljakarta/validation/metadata/ConstraintDescriptor<*>;>;"
        }
        ("metadata/ConstraintDescriptor", "unwrap") => {
            "<U:Ljava/lang/Object;>(Ljava/lang/Class<TU;>;)TU;"
        }
        ("metadata/ElementDescriptor" | "metadata/CrossParameterDescriptor", "getElementClass") => {
            "()Ljava/lang/Class<*>;"
        }
        (
            "metadata/ElementDescriptor" | "metadata/ExecutableDescriptor",
            "getConstraintDescriptors",
        ) => "()Ljava/util/Set<Ljakarta/validation/metadata/ConstraintDescriptor<*>;>;",
        ("metadata/BeanDescriptor", "getConstraintsForMethod") => {
            "(Ljava/lang/String;[Ljava/lang/Class<*>;)Ljakarta/validation/metadata/MethodDescriptor;"
        }
        ("metadata/BeanDescriptor", "getConstrainedMethods") => {
            "(Ljakarta/validation/metadata/MethodType;[Ljakarta/validation/metadata/MethodType;)Ljava/util/Set<Ljakarta/validation/metadata/MethodDescriptor;>;"
        }
        ("metadata/BeanDescriptor", "getConstraintsForConstructor") => {
            "([Ljava/lang/Class<*>;)Ljakarta/validation/metadata/ConstructorDescriptor;"
        }
        ("metadata/BeanDescriptor", "getConstrainedConstructors") => {
            "()Ljava/util/Set<Ljakarta/validation/metadata/ConstructorDescriptor;>;"
        }
        ("metadata/ExecutableDescriptor", "getParameterDescriptors") => {
            "()Ljava/util/List<Ljakarta/validation/metadata/ParameterDescriptor;>;"
        }
        ("metadata/BeanDescriptor", "getConstrainedProperties") => {
            "()Ljava/util/Set<Ljakarta/validation/metadata/PropertyDescriptor;>;"
        }
        ("metadata/ContainerDescriptor", "getConstrainedContainerElementTypes") => {
            "()Ljava/util/Set<Ljakarta/validation/metadata/ContainerElementTypeDescriptor;>;"
        }
        ("metadata/CascadableDescriptor", "getGroupConversions") => {
            "()Ljava/util/Set<Ljakarta/validation/metadata/GroupConversionDescriptor;>;"
        }
        ("metadata/ElementDescriptor$ConstraintFinder", "unorderedAndMatchingGroups") => {
            "([Ljava/lang/Class<*>;)Ljakarta/validation/metadata/ElementDescriptor$ConstraintFinder;"
        }
        ("metadata/ElementDescriptor$ConstraintFinder", "getConstraintDescriptors") => {
            "()Ljava/util/Set<Ljakarta/validation/metadata/ConstraintDescriptor<*>;>;"
        }
        ("Validator", "validate") => {
            "<T:Ljava/lang/Object;>(TT;[Ljava/lang/Class<*>;)Ljava/util/Set<Ljakarta/validation/ConstraintViolation<TT;>;>;"
        }
        ("Validator", "validateProperty") => {
            "<T:Ljava/lang/Object;>(TT;Ljava/lang/String;[Ljava/lang/Class<*>;)Ljava/util/Set<Ljakarta/validation/ConstraintViolation<TT;>;>;"
        }
        ("Validator", "validateValue") => {
            "<T:Ljava/lang/Object;>(Ljava/lang/Class<TT;>;Ljava/lang/String;Ljava/lang/Object;[Ljava/lang/Class<*>;)Ljava/util/Set<Ljakarta/validation/ConstraintViolation<TT;>;>;"
        }
        ("Validator", "getConstraintsForClass") => {
            "(Ljava/lang/Class<*>;)Ljakarta/validation/metadata/BeanDescriptor;"
        }
        ("Validator", "unwrap") => "<T:Ljava/lang/Object;>(Ljava/lang/Class<TT;>;)TT;",
        ("ConstraintViolation", "getRootBean") => "()TT;",
        ("ConstraintViolation", "getRootBeanClass") => "()Ljava/lang/Class<TT;>;",
        ("ConstraintViolation" | "MessageInterpolator$Context", "getConstraintDescriptor") => {
            "()Ljakarta/validation/metadata/ConstraintDescriptor<*>;"
        }
        ("ConstraintViolation", "unwrap") => "<U:Ljava/lang/Object;>(Ljava/lang/Class<TU;>;)TU;",
        ("ParameterNameProvider", "getParameterNames")
            if descriptor == "(Ljava/lang/reflect/Constructor;)Ljava/util/List;" =>
        {
            "(Ljava/lang/reflect/Constructor<*>;)Ljava/util/List<Ljava/lang/String;>;"
        }
        ("ParameterNameProvider", "getParameterNames")
            if descriptor == "(Ljava/lang/reflect/Method;)Ljava/util/List;" =>
        {
            "(Ljava/lang/reflect/Method;)Ljava/util/List<Ljava/lang/String;>;"
        }
        ("ValidatorFactory", "unwrap") => "<T:Ljava/lang/Object;>(Ljava/lang/Class<TT;>;)TT;",
        ("metadata/ContainerElementTypeDescriptor", "getContainerClass")
        | ("metadata/GroupConversionDescriptor", "getFrom" | "getTo") => "()Ljava/lang/Class<*>;",
        _ => return None,
    })
}
