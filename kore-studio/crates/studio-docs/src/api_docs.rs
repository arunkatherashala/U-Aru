//! API documentation module for KORE Studio API reference.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Represents a parameter in an API function.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiParameter {
    /// Parameter name.
    pub name: String,
    /// Parameter type.
    pub param_type: String,
    /// Parameter description.
    pub description: String,
    /// Whether the parameter is required.
    pub required: bool,
    /// Default value if any.
    pub default_value: Option<String>,
}

impl ApiParameter {
    /// Creates a new API parameter.
    pub fn new(name: String, param_type: String, description: String) -> Self {
        Self {
            name,
            param_type,
            description,
            required: true,
            default_value: None,
        }
    }

    /// Marks this parameter as optional.
    pub fn optional(mut self) -> Self {
        self.required = false;
        self
    }

    /// Sets the default value.
    pub fn with_default(mut self, value: String) -> Self {
        self.default_value = Some(value);
        self
    }
}

/// Represents a function in the API.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiFunction {
    /// Function name.
    pub name: String,
    /// Function description.
    pub description: String,
    /// Return type.
    pub return_type: String,
    /// Parameters.
    pub parameters: Vec<ApiParameter>,
    /// Example usage.
    pub example: Option<String>,
    /// Exceptions/errors that can be thrown.
    pub exceptions: Vec<String>,
    /// Whether this is deprecated.
    pub deprecated: bool,
    /// Deprecation message if deprecated.
    pub deprecation_message: Option<String>,
}

impl ApiFunction {
    /// Creates a new API function.
    pub fn new(name: String, description: String, return_type: String) -> Self {
        Self {
            name,
            description,
            return_type,
            parameters: Vec::new(),
            example: None,
            exceptions: Vec::new(),
            deprecated: false,
            deprecation_message: None,
        }
    }

    /// Adds a parameter.
    pub fn add_parameter(&mut self, param: ApiParameter) {
        self.parameters.push(param);
    }

    /// Sets an example.
    pub fn with_example(mut self, example: String) -> Self {
        self.example = Some(example);
        self
    }

    /// Adds an exception.
    pub fn add_exception(&mut self, exception: String) {
        self.exceptions.push(exception);
    }

    /// Marks as deprecated.
    pub fn mark_deprecated(&mut self, message: String) {
        self.deprecated = true;
        self.deprecation_message = Some(message);
    }

    /// Returns required parameters only.
    pub fn required_parameters(&self) -> Vec<&ApiParameter> {
        self.parameters.iter().filter(|p| p.required).collect()
    }

    /// Returns optional parameters only.
    pub fn optional_parameters(&self) -> Vec<&ApiParameter> {
        self.parameters.iter().filter(|p| !p.required).collect()
    }

    /// Gets the number of parameters.
    pub fn parameter_count(&self) -> usize {
        self.parameters.len()
    }
}

/// Represents a module in the API documentation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiModule {
    /// Module name.
    pub name: String,
    /// Module description.
    pub description: String,
    /// Functions in this module.
    pub functions: Vec<ApiFunction>,
    /// Related modules.
    pub related_modules: Vec<String>,
}

impl ApiModule {
    /// Creates a new API module.
    pub fn new(name: String, description: String) -> Self {
        Self {
            name,
            description,
            functions: Vec::new(),
            related_modules: Vec::new(),
        }
    }

    /// Adds a function to this module.
    pub fn add_function(&mut self, function: ApiFunction) {
        self.functions.push(function);
    }

    /// Adds a related module reference.
    pub fn add_related_module(&mut self, module_name: String) {
        self.related_modules.push(module_name);
    }

    /// Returns the number of functions.
    pub fn function_count(&self) -> usize {
        self.functions.len()
    }

    /// Finds a function by name.
    pub fn find_function(&self, name: &str) -> Option<&ApiFunction> {
        self.functions.iter().find(|f| f.name == name)
    }

    /// Gets all deprecated functions.
    pub fn deprecated_functions(&self) -> Vec<&ApiFunction> {
        self.functions.iter().filter(|f| f.deprecated).collect()
    }
}

/// Represents a reference or link in API documentation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiDocReference {
    /// Reference title.
    pub title: String,
    /// URL or link target.
    pub url: String,
    /// Reference type (e.g., "external", "internal").
    pub ref_type: String,
}

impl ApiDocReference {
    /// Creates a new API reference.
    pub fn new(title: String, url: String) -> Self {
        Self {
            title,
            url,
            ref_type: "internal".to_string(),
        }
    }

    /// Sets reference type to external.
    pub fn external(mut self) -> Self {
        self.ref_type = "external".to_string();
        self
    }
}

/// Represents complete API documentation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiDoc {
    /// Documentation title.
    pub title: String,
    /// API version.
    pub version: String,
    /// Documentation description.
    pub description: String,
    /// API modules.
    pub modules: Vec<ApiModule>,
    /// References and links.
    pub references: Vec<ApiDocReference>,
    /// Changelog entries.
    pub changelog: HashMap<String, String>,
}

impl ApiDoc {
    /// Creates a new API documentation.
    pub fn new(title: String, version: String) -> Self {
        Self {
            title,
            version,
            description: String::new(),
            modules: Vec::new(),
            references: Vec::new(),
            changelog: HashMap::new(),
        }
    }

    /// Sets the description.
    pub fn with_description(mut self, description: String) -> Self {
        self.description = description;
        self
    }

    /// Adds a module.
    pub fn add_module(&mut self, module: ApiModule) {
        self.modules.push(module);
    }

    /// Adds a reference.
    pub fn add_reference(&mut self, reference: ApiDocReference) {
        self.references.push(reference);
    }

    /// Adds a changelog entry.
    pub fn add_changelog_entry(&mut self, version: String, entry: String) {
        self.changelog.insert(version, entry);
    }

    /// Returns the number of modules.
    pub fn module_count(&self) -> usize {
        self.modules.len()
    }

    /// Gets total function count across all modules.
    pub fn total_function_count(&self) -> usize {
        self.modules.iter().map(|m| m.function_count()).sum()
    }

    /// Finds a module by name.
    pub fn find_module(&self, name: &str) -> Option<&ApiModule> {
        self.modules.iter().find(|m| m.name == name)
    }

    /// Finds a function across all modules by name.
    pub fn find_function(&self, function_name: &str) -> Option<(&ApiModule, &ApiFunction)> {
        for module in &self.modules {
            if let Some(function) = module.find_function(function_name) {
                return Some((module, function));
            }
        }
        None
    }

    /// Gets all deprecated functions across all modules.
    pub fn all_deprecated_functions(&self) -> Vec<(&ApiModule, &ApiFunction)> {
        let mut result = Vec::new();
        for module in &self.modules {
            for func in module.deprecated_functions() {
                result.push((module, func));
            }
        }
        result
    }
}

impl PartialEq for ApiDoc {
    fn eq(&self, other: &Self) -> bool {
        self.title == other.title
            && self.version == other.version
            && self.modules == other.modules
    }
}

/// Errors specific to API documentation operations.
#[derive(Debug, Clone, PartialEq)]
pub enum ApiDocError {
    /// Module not found.
    ModuleNotFound(String),
    /// Function not found.
    FunctionNotFound(String),
    /// Invalid version format.
    InvalidVersion(String),
    /// Content validation failed.
    InvalidContent(String),
}

impl std::fmt::Display for ApiDocError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiDocError::ModuleNotFound(m) => write!(f, "Module '{}' not found", m),
            ApiDocError::FunctionNotFound(fn_name) => write!(f, "Function '{}' not found", fn_name),
            ApiDocError::InvalidVersion(v) => write!(f, "Invalid version format: {}", v),
            ApiDocError::InvalidContent(e) => write!(f, "Invalid content: {}", e),
        }
    }
}

impl std::error::Error for ApiDocError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_api_parameter_creation() {
        let param = ApiParameter::new("count".to_string(), "i32".to_string(), "Number of items".to_string());
        assert_eq!(param.name, "count");
        assert_eq!(param.param_type, "i32");
        assert!(param.required);
        assert_eq!(param.default_value, None);
    }

    #[test]
    fn test_api_parameter_optional() {
        let param = ApiParameter::new("name".to_string(), "String".to_string(), "Name".to_string())
            .optional();

        assert!(!param.required);
    }

    #[test]
    fn test_api_parameter_with_default() {
        let param = ApiParameter::new("name".to_string(), "String".to_string(), "Name".to_string())
            .optional()
            .with_default("default".to_string());

        assert_eq!(param.default_value, Some("default".to_string()));
    }

    #[test]
    fn test_api_function_creation() {
        let func = ApiFunction::new("getData".to_string(), "Retrieves data".to_string(), "String".to_string());
        assert_eq!(func.name, "getData");
        assert_eq!(func.return_type, "String");
        assert!(!func.deprecated);
    }

    #[test]
    fn test_api_function_add_parameter() {
        let mut func = ApiFunction::new("getData".to_string(), "Get data".to_string(), "String".to_string());
        let param = ApiParameter::new("id".to_string(), "i32".to_string(), "Item ID".to_string());

        func.add_parameter(param);
        assert_eq!(func.parameter_count(), 1);
    }

    #[test]
    fn test_api_function_with_example() {
        let func = ApiFunction::new("getData".to_string(), "Get data".to_string(), "String".to_string())
            .with_example("let data = getData(1);".to_string());

        assert_eq!(func.example.unwrap(), "let data = getData(1);");
    }

    #[test]
    fn test_api_function_add_exception() {
        let mut func = ApiFunction::new("getData".to_string(), "Get data".to_string(), "String".to_string());
        func.add_exception("NotFound".to_string());
        func.add_exception("AccessDenied".to_string());

        assert_eq!(func.exceptions.len(), 2);
    }

    #[test]
    fn test_api_function_mark_deprecated() {
        let mut func = ApiFunction::new("oldFunc".to_string(), "Old function".to_string(), "String".to_string());
        func.mark_deprecated("Use newFunc instead".to_string());

        assert!(func.deprecated);
        assert_eq!(func.deprecation_message, Some("Use newFunc instead".to_string()));
    }

    #[test]
    fn test_api_function_required_parameters() {
        let mut func = ApiFunction::new("func".to_string(), "Func".to_string(), "String".to_string());
        func.add_parameter(ApiParameter::new("req".to_string(), "i32".to_string(), "Required".to_string()));
        func.add_parameter(ApiParameter::new("opt".to_string(), "String".to_string(), "Optional".to_string()).optional());

        assert_eq!(func.required_parameters().len(), 1);
        assert_eq!(func.optional_parameters().len(), 1);
    }

    #[test]
    fn test_api_module_creation() {
        let module = ApiModule::new("core".to_string(), "Core module".to_string());
        assert_eq!(module.name, "core");
        assert_eq!(module.function_count(), 0);
    }

    #[test]
    fn test_api_module_add_function() {
        let mut module = ApiModule::new("core".to_string(), "Core module".to_string());
        let func = ApiFunction::new("func1".to_string(), "Function 1".to_string(), "String".to_string());

        module.add_function(func);
        assert_eq!(module.function_count(), 1);
    }

    #[test]
    fn test_api_module_find_function() {
        let mut module = ApiModule::new("core".to_string(), "Core module".to_string());
        module.add_function(ApiFunction::new("func1".to_string(), "Func 1".to_string(), "String".to_string()));
        module.add_function(ApiFunction::new("func2".to_string(), "Func 2".to_string(), "String".to_string()));

        assert!(module.find_function("func1").is_some());
        assert!(module.find_function("missing").is_none());
    }

    #[test]
    fn test_api_module_deprecated_functions() {
        let mut module = ApiModule::new("core".to_string(), "Core module".to_string());

        let mut func1 = ApiFunction::new("old".to_string(), "Old".to_string(), "String".to_string());
        func1.mark_deprecated("Deprecated".to_string());
        module.add_function(func1);
        module.add_function(ApiFunction::new("new".to_string(), "New".to_string(), "String".to_string()));

        assert_eq!(module.deprecated_functions().len(), 1);
    }

    #[test]
    fn test_api_module_add_related_module() {
        let mut module = ApiModule::new("core".to_string(), "Core module".to_string());
        module.add_related_module("utils".to_string());
        module.add_related_module("helpers".to_string());

        assert_eq!(module.related_modules.len(), 2);
    }

    #[test]
    fn test_api_reference_creation() {
        let ref_doc = ApiDocReference::new("Guide".to_string(), "https://example.com".to_string());
        assert_eq!(ref_doc.title, "Guide");
        assert_eq!(ref_doc.url, "https://example.com");
        assert_eq!(ref_doc.ref_type, "internal");
    }

    #[test]
    fn test_api_reference_external() {
        let ref_doc = ApiDocReference::new("External".to_string(), "https://external.com".to_string()).external();
        assert_eq!(ref_doc.ref_type, "external");
    }

    #[test]
    fn test_api_doc_creation() {
        let api = ApiDoc::new("My API".to_string(), "1.0.0".to_string());
        assert_eq!(api.title, "My API");
        assert_eq!(api.version, "1.0.0");
        assert_eq!(api.module_count(), 0);
    }

    #[test]
    fn test_api_doc_with_description() {
        let api = ApiDoc::new("My API".to_string(), "1.0.0".to_string())
            .with_description("Complete API documentation".to_string());

        assert_eq!(api.description, "Complete API documentation");
    }

    #[test]
    fn test_api_doc_add_module() {
        let mut api = ApiDoc::new("My API".to_string(), "1.0.0".to_string());
        let module = ApiModule::new("core".to_string(), "Core".to_string());

        api.add_module(module);
        assert_eq!(api.module_count(), 1);
    }

    #[test]
    fn test_api_doc_find_module() {
        let mut api = ApiDoc::new("My API".to_string(), "1.0.0".to_string());
        api.add_module(ApiModule::new("core".to_string(), "Core".to_string()));
        api.add_module(ApiModule::new("utils".to_string(), "Utils".to_string()));

        assert!(api.find_module("core").is_some());
        assert!(api.find_module("missing").is_none());
    }

    #[test]
    fn test_api_doc_total_function_count() {
        let mut api = ApiDoc::new("My API".to_string(), "1.0.0".to_string());

        let mut module1 = ApiModule::new("core".to_string(), "Core".to_string());
        module1.add_function(ApiFunction::new("f1".to_string(), "F1".to_string(), "String".to_string()));
        module1.add_function(ApiFunction::new("f2".to_string(), "F2".to_string(), "String".to_string()));
        api.add_module(module1);

        let mut module2 = ApiModule::new("utils".to_string(), "Utils".to_string());
        module2.add_function(ApiFunction::new("f3".to_string(), "F3".to_string(), "String".to_string()));
        api.add_module(module2);

        assert_eq!(api.total_function_count(), 3);
    }

    #[test]
    fn test_api_doc_find_function() {
        let mut api = ApiDoc::new("My API".to_string(), "1.0.0".to_string());

        let mut module = ApiModule::new("core".to_string(), "Core".to_string());
        module.add_function(ApiFunction::new("getData".to_string(), "Get".to_string(), "String".to_string()));
        api.add_module(module);

        let result = api.find_function("getData");
        assert!(result.is_some());
        assert_eq!(result.unwrap().1.name, "getData");
    }

    #[test]
    fn test_api_doc_all_deprecated_functions() {
        let mut api = ApiDoc::new("My API".to_string(), "1.0.0".to_string());

        let mut module = ApiModule::new("core".to_string(), "Core".to_string());

        let mut old = ApiFunction::new("old".to_string(), "Old".to_string(), "String".to_string());
        old.mark_deprecated("Deprecated".to_string());
        module.add_function(old);

        let mut newer = ApiFunction::new("old2".to_string(), "Old2".to_string(), "String".to_string());
        newer.mark_deprecated("Also deprecated".to_string());
        module.add_function(newer);

        module.add_function(ApiFunction::new("new".to_string(), "New".to_string(), "String".to_string()));
        api.add_module(module);

        assert_eq!(api.all_deprecated_functions().len(), 2);
    }

    #[test]
    fn test_api_doc_add_reference() {
        let mut api = ApiDoc::new("My API".to_string(), "1.0.0".to_string());
        api.add_reference(ApiDocReference::new("Guide".to_string(), "https://guide.com".to_string()));
        api.add_reference(ApiDocReference::new("Examples".to_string(), "https://examples.com".to_string()));

        assert_eq!(api.references.len(), 2);
    }

    #[test]
    fn test_api_doc_add_changelog_entry() {
        let mut api = ApiDoc::new("My API".to_string(), "1.0.0".to_string());
        api.add_changelog_entry("1.0.0".to_string(), "Initial release".to_string());
        api.add_changelog_entry("1.1.0".to_string(), "Added new features".to_string());

        assert_eq!(api.changelog.len(), 2);
    }

    #[test]
    fn test_api_doc_equality() {
        let api1 = ApiDoc::new("My API".to_string(), "1.0.0".to_string());
        let api2 = ApiDoc::new("My API".to_string(), "1.0.0".to_string());

        assert_eq!(api1, api2);
    }

    #[test]
    fn test_api_doc_inequality() {
        let api1 = ApiDoc::new("API1".to_string(), "1.0.0".to_string());
        let api2 = ApiDoc::new("API2".to_string(), "1.0.0".to_string());

        assert_ne!(api1, api2);
    }

    #[test]
    fn test_api_error_display() {
        let err = ApiDocError::ModuleNotFound("core".to_string());
        assert_eq!(err.to_string(), "Module 'core' not found");

        let err = ApiDocError::FunctionNotFound("getData".to_string());
        assert_eq!(err.to_string(), "Function 'getData' not found");
    }

    #[test]
    fn test_api_error_clone_and_eq() {
        let err = ApiDocError::InvalidVersion("2.0".to_string());
        let err_clone = err.clone();
        assert_eq!(err, err_clone);
    }

    #[test]
    fn test_complete_api_structure() {
        let mut api = ApiDoc::new("Complete API".to_string(), "1.5.0".to_string())
            .with_description("A comprehensive API".to_string());

        api.add_changelog_entry("1.5.0".to_string(), "Major update".to_string());
        api.add_reference(ApiDocReference::new("Docs".to_string(), "https://docs.example.com".to_string()).external());

        for i in 1..=3 {
            let mut module = ApiModule::new(format!("module{}", i), format!("Module {}", i));

            for j in 1..=5 {
                let mut func = ApiFunction::new(
                    format!("func{}", j),
                    format!("Function {}", j),
                    "String".to_string(),
                );

                func.add_parameter(ApiParameter::new("id".to_string(), "i32".to_string(), "ID".to_string()));
                func.add_parameter(ApiParameter::new("name".to_string(), "String".to_string(), "Name".to_string()).optional());
                func.add_exception("Error".to_string());

                module.add_function(func);
            }

            api.add_module(module);
        }

        assert_eq!(api.module_count(), 3);
        assert_eq!(api.total_function_count(), 15);
        assert!(api.find_function("func1").is_some());
    }
}
