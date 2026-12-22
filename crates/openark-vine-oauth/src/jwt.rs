#[cfg(feature = "client")]
use jiff::Timestamp;
#[cfg(feature = "client")]
use jsonwebtoken::{Algorithm, Validation, dangerous::insecure_decode, get_current_timestamp};
#[cfg(feature = "schemars")]
use schemars::JsonSchema;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

#[cfg(feature = "client")]
use crate::error::{ErrorInvalidToken, ErrorKind};

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub(crate) struct JsonWebTokenClaims {
    pub exp: i64,
    pub iat: i64,
    // pub sub: String,
    pub name: String,
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub groups: Vec<String>,
    pub preferred_username: String,
    pub email: String,
}

#[cfg(feature = "client")]
impl JsonWebTokenClaims {
    pub(crate) fn decode(token: &str) -> Result<Self, ErrorKind> {
        let token = insecure_decode::<Self>(token).map_err(|error| {
            #[cfg(feature = "tracing")]
            ::tracing::warn!("{error}");
            ErrorKind::InvalidToken(ErrorInvalidToken::MalformedJwtToken)
        })?;
        if !matches!(
            token.header.alg,
            Algorithm::HS256 | Algorithm::HS512 | Algorithm::RS256 | Algorithm::RS512
        ) {
            return Err(ErrorKind::InvalidToken(
                ErrorInvalidToken::MalformedJwtToken,
            ));
        }
        let claims = token.claims;
        let expires = u64::try_from(claims.exp)
            .map_err(|_| ErrorKind::InvalidToken(ErrorInvalidToken::MalformedJwtToken))?;
        if expires < get_current_timestamp().saturating_sub(Validation::default().leeway) {
            return Err(ErrorKind::InvalidToken(
                ErrorInvalidToken::AccessTokenExpired,
            ));
        }
        Ok(claims)
    }

    #[inline]
    fn expired_at(&self) -> Option<Timestamp> {
        Timestamp::from_second(self.exp as _).ok()
    }

    pub(crate) fn is_expired(&self) -> bool {
        self.expired_at().is_none_or(|exp| exp >= Timestamp::now())
    }
}
